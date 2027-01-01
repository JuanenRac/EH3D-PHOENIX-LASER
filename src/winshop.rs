// =============================================================================
// EH3D-PHOENIX-LASER - src/winshop.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - what the window does at the machine and with the results of the tests.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! The part of the state of the window for the shop floor: the saved answer of the controller to `$$` (once it is read, a serious finding refuses the export and the send), the meaning of an
//! alarm or of an error, the drawing repeated in a grid, the extra passes of the layers (and writing them into the settings file), the result of a test written into the library and another library brought into it. Nothing here talks to a machine: the answer of the
//! controller is a file the person saved and the alarm is text the person types.

use crate::calibrate::kerf_from_gap;
use crate::grblcodes;
use crate::grblset::{self, Finding};
use crate::lang::{Lang, Msg};
use crate::libedit::{self, Measured, OnClash};
use crate::repeat;
use crate::safety;
use crate::server::{Conn, MaterialTest};
use crate::sublayers::{self, SubLayer, MAX_SUBLAYERS_PER_LAYER};
use crate::vconfig::{self, LayerMode, LayerParams};
use crate::vector::Drawing;
use crate::wincamera::word;
use crate::window::{
    name_of, parse_drawing, read_file_up_to, write_atomic, LayerField, Status, Window,
};
use crate::winwords::Word;
use eh3d_serverclient::json::quote;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;

/// The largest settings file that is written again.
const MAX_SETTINGS_BYTES: u64 = 1024 * 1024;

/// The boxes of an extra pass, in this order.
pub const PASS_BOXES: usize = 3;

/// An extra pass over a layer as the window shows it: its power, its speed and its passes are typed; the rest is what the pass was made with.
#[derive(Debug, Clone, PartialEq)]
pub struct SubRow {
    pub layer: String,
    pub label: String,
    pub mode: LayerMode,
    /// Power (percent), speed (mm/min) and passes.
    pub fields: [String; PASS_BOXES],
    base: LayerParams,
}

impl SubRow {
    fn new(layer: &str, label: &str, p: &LayerParams) -> SubRow {
        SubRow {
            layer: layer.to_string(),
            label: label.to_string(),
            mode: p.mode,
            fields: [
                p.power_percent.to_string(),
                p.speed_mm_min.to_string(),
                p.passes.to_string(),
            ],
            base: *p,
        }
    }
}

/// The boxes of the result of a test, as they are typed; an empty box leaves that value of the material as it is.
#[derive(Debug, Clone, PartialEq)]
pub struct TestResult {
    /// The material; empty for the one that is chosen in the library.
    pub name: String,
    pub power: String,
    pub speed: String,
    pub passes: String,
    /// The gap measured on the strips of the test of the width of the beam (mm).
    pub gap: String,
    pub strips: String,
}

impl Default for TestResult {
    fn default() -> Self {
        TestResult {
            name: String::new(),
            power: String::new(),
            speed: String::new(),
            passes: String::new(),
            gap: String::new(),
            strips: "10".to_string(),
        }
    }
}

/// The state of this part of the window.
#[derive(Debug, Default)]
pub struct Shop {
    /// The saved answer of the controller that was read: the name of its file and its settings.
    pub controller: Option<(String, grblset::Dump)>,
    /// A full power of the controller that is not the one of the box is only a warning (off unless the settings or the person say it).
    pub s_max_warns: bool,
    /// The alarm or the error that is typed to be explained.
    pub alarm: String,
    /// The extra passes of the layers of the drawing.
    pub passes: Vec<SubRow>,
    /// The row of the table of layers a new pass is made for, and its name.
    pub new_layer: usize,
    pub new_label: String,
    /// The boxes of the grid: columns, rows and the gap (mm); an empty one is 1, 1 and 2.
    pub grid: [String; 3],
    /// The grid the drawing stands in: columns, rows and the gap (mm).
    pub repeated: Option<(usize, usize, f64)>,
    /// A line that is drawn twice in a layer is cut once.
    pub merge_doubled: bool,
    pub result: TestResult,
    /// The result that would write over other values and has to be asked for again.
    pub(crate) record_armed: Option<(String, Measured)>,
    /// Another library whose merge waits for the person: its file and the names both have with other values.
    pub merge_pending: Option<(PathBuf, Vec<String>)>,
}

/// The number of a box, if it holds one; what is not a number is said with the name of the box, in the language of the window.
fn typed(text: &str, what: &str, lang: Lang) -> Result<Option<f64>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    t.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .map(Some)
        .ok_or_else(|| Word::NotNumberAt.with(lang, &[what, t]))
}

fn whole(v: f64, what: &str, lang: Lang) -> Result<u32, String> {
    if v.fract() == 0.0 && (1.0..=1_000_000.0).contains(&v) {
        Ok(v as u32)
    } else {
        Err(Word::NotWholeAt.with(lang, &[what, &v.to_string()]))
    }
}

impl Window {
    /// Says what went wrong; false, for the callers that answer whether it was done.
    fn refused(&mut self, why: String) -> bool {
        self.status = Status::Failed(why);
        false
    }

    // ------------------------------------------------------------ the controller

    /// Reads a saved answer of the controller to `$$`. A file that cannot be read leaves the one that was read before.
    pub fn load_controller(&mut self, path: &Path) -> bool {
        let read = read_file_up_to(path, grblset::MAX_DUMP_BYTES as u64).and_then(|bytes| {
            crate::vector::decode_text(&bytes)
                .and_then(grblset::parse)
                .map_err(|e| format!("{}: {e}", path.display()))
        });
        match read {
            Ok(dump) => {
                let count = dump.len();
                self.shop.controller = Some((name_of(path), dump));
                self.mark_stale();
                self.status = Status::ControllerLoaded(name_of(path), count);
                true
            }
            Err(e) => self.refused(e),
        }
    }

    /// Lets the answer of the controller go: its state is unknown again.
    pub fn forget_controller(&mut self) {
        if self.shop.controller.take().is_some() {
            self.mark_stale();
            self.status = Status::Ready;
        }
    }

    /// What the answer that was read says against the `S` of full power of the box and the bed of the settings; `None` when no answer was read. The speed of a program is compared when it is
    /// exported, sent or reported.
    pub fn controller_findings(&self) -> Option<Vec<Finding>> {
        let (_, dump) = self.shop.controller.as_ref()?;
        let s_max = self.s_max_of_box();
        let found = grblset::check(
            dump,
            &grblset::Expect {
                s_max,
                bed_mm: self.settings.machine.bed_mm,
                max_feed_mm_min: None,
                arc_tolerance_mm: None,
            },
        );
        Some(grblset::judge(found, self.shop.s_max_warns))
    }

    /// The switch that turns a different full power into a warning.
    pub fn set_s_max_warns(&mut self, on: bool) {
        if self.shop.s_max_warns != on {
            self.shop.s_max_warns = on;
            self.mark_stale();
        }
    }

    /// The program may not be sent when the answer of the controller that was read has a serious finding against it.
    pub(crate) fn controller_refuses(&self, program: &str, s_max: u32) -> Result<(), Status> {
        let Some((_, dump)) = &self.shop.controller else {
            return Ok(());
        };
        let (Some(limits), Some(mut verdict)) =
            (self.verify_limits(s_max), self.verdict_of(program, s_max))
        else {
            return Err(Status::Failed(Word::NotCompared.tr(self.lang).to_string()));
        };
        let serious: Vec<Finding> = verdict
            .add_controller(dump, &limits, self.shop.s_max_warns)
            .into_iter()
            .filter(|f| f.kind.serious())
            .collect();
        if serious.is_empty() {
            Ok(())
        } else {
            Err(Status::ControllerRefused(serious))
        }
    }

    /// The meaning of the alarm or the error that is typed, in the language of the window; `None` while the box is empty.
    pub fn alarm_answer(&self) -> Option<Result<&'static str, String>> {
        let text = self.shop.alarm.trim();
        (!text.is_empty()).then(|| grblcodes::explain(text, self.lang))
    }

    // ------------------------------------------------------------ step and repeat

    /// An override of an object names one shape, so in a grid it would reach the first copy only: the grid is refused while there is one.
    fn grid_reaches_objects(&self, single: &Drawing) -> Result<(), Status> {
        let named = self
            .settings
            .objects
            .overrides
            .iter()
            .any(|o| single.shapes.iter().any(|s| s.id == o.id));
        if named {
            Err(Status::RepeatObjects)
        } else {
            Ok(())
        }
    }

    /// The drawing as the work takes it: the one of the file, or its grid.
    pub(crate) fn in_grid(&self, single: Drawing) -> Result<Drawing, Status> {
        let Some((columns, rows, gap)) = self.shop.repeated else {
            return Ok(single);
        };
        self.grid_reaches_objects(&single)?;
        repeat::grid(&single, columns, rows, (gap, gap))
            .map(|made| made.drawing)
            .map_err(Status::Failed)
    }

    fn single_drawing(&self) -> Result<Drawing, Status> {
        let file = self.vector.as_ref().ok_or(Status::NeedVector)?;
        let opts = self.read_options()?;
        parse_drawing(&file.bytes, &file.ext, &opts).map_err(Status::Failed)
    }

    /// Makes `drawing` the one that is shown and counted; what is typed in the table of layers stays.
    fn show_shapes(&mut self, drawing: Drawing) {
        for info in crate::cut::layers(&drawing, &self.settings) {
            if let Some(row) = self.rows.iter_mut().find(|r| r.key == info.key) {
                row.shapes = info.shapes;
            }
        }
        if let Some(file) = self.vector.as_mut() {
            file.drawing = drawing;
        }
        self.mark_stale();
    }

    fn try_repeat(&mut self) -> Result<usize, Status> {
        let single = self.single_drawing()?;
        let lang = self.lang;
        let [columns, rows, gap] = &self.shop.grid;
        let side = |text: &str, what: &str| {
            let v = typed(text, what, lang)?.unwrap_or(1.0);
            whole(v, what, lang).map(|v| v as usize)
        };
        let columns = side(columns, Msg::RepeatColumns.tr(lang)).map_err(Status::Failed)?;
        let rows = side(rows, Msg::RepeatRows.tr(lang)).map_err(Status::Failed)?;
        let gap = typed(gap, Msg::RepeatGap.tr(lang), lang)
            .map_err(Status::Failed)?
            .unwrap_or(2.0);
        self.grid_reaches_objects(&single)?;
        let made = repeat::grid(&single, columns, rows, (gap, gap)).map_err(Status::Failed)?;
        self.shop.repeated = Some((columns, rows, gap));
        self.show_shapes(made.drawing);
        Ok(made.copies)
    }

    /// Repeats the drawing that is open in the grid of the boxes (always from one copy of the file, never a grid of a grid). The program has to be worked out again, and is checked against the
    /// bed and the limits like any other. The file is not touched and the grid is not kept in the project.
    pub fn repeat_drawing(&mut self) -> bool {
        match self.try_repeat() {
            Ok(copies) => {
                self.status = Status::Repeated(copies);
                true
            }
            Err(status) => {
                self.status = status;
                false
            }
        }
    }

    /// Goes back to the one copy of the file.
    pub fn repeat_undo(&mut self) -> bool {
        if self.shop.repeated.is_none() {
            return false;
        }
        match self.single_drawing() {
            Ok(single) => {
                self.shop.repeated = None;
                self.show_shapes(single);
                self.status = Status::Ready;
                true
            }
            Err(status) => {
                self.status = status;
                false
            }
        }
    }

    // ------------------------------------------------------------ the extra passes

    /// The extra passes of the settings file, for the layers of the drawing that is open.
    pub(crate) fn rebuild_passes(&mut self) {
        self.shop.passes = self
            .settings
            .sublayers
            .iter()
            .filter(|sub| self.rows.iter().any(|r| r.key == sub.layer))
            .map(|sub| SubRow::new(&sub.layer, &sub.label, &sub.params))
            .collect();
        self.shop.new_layer = 0;
    }

    fn try_add_pass(&mut self) -> Result<(), String> {
        let row = self
            .rows
            .get(self.shop.new_layer)
            .cloned()
            .ok_or_else(|| Word::OpenDrawingFirst.tr(self.lang).to_string())?;
        let label = self.shop.new_label.trim().to_lowercase();
        sublayers::check_label(&label)?;
        let of_layer = self.shop.passes.iter().filter(|p| p.layer == row.key);
        if of_layer.clone().any(|p| p.label == label) {
            return Err(Word::SublayerThere.with(self.lang, &[&row.key, &label]));
        }
        if of_layer.count() >= MAX_SUBLAYERS_PER_LAYER {
            return Err(Word::TooManySublayers
                .with(self.lang, &[&row.key, &MAX_SUBLAYERS_PER_LAYER.to_string()]));
        }
        let params = self.layer_params(&row).map_err(|s| s.text(self.lang))?;
        self.shop
            .passes
            .push(SubRow::new(&row.key, &label, &params));
        self.shop.new_label.clear();
        Ok(())
    }

    /// Adds a pass to the layer that is chosen, with the settings its row has now. It lives in the window until [`Window::save_passes`] writes it.
    pub fn add_pass(&mut self) -> bool {
        match self.try_add_pass() {
            Ok(()) => {
                self.mark_stale();
                true
            }
            Err(e) => self.refused(e),
        }
    }

    pub fn remove_pass(&mut self, at: usize) {
        if at < self.shop.passes.len() {
            self.shop.passes.remove(at);
            self.mark_stale();
        }
    }

    pub fn set_pass_field(&mut self, at: usize, field: usize, text: String) {
        if let Some(slot) = self
            .shop
            .passes
            .get_mut(at)
            .and_then(|p| p.fields.get_mut(field))
        {
            if *slot != text {
                *slot = text;
                self.mark_stale();
            }
        }
    }

    pub fn set_pass_mode(&mut self, at: usize, mode: LayerMode) {
        if let Some(p) = self.shop.passes.get_mut(at) {
            if p.mode != mode {
                p.mode = mode;
                self.mark_stale();
            }
        }
    }

    fn try_save_passes(&mut self) -> Result<Status, Status> {
        let path = self.config_path.clone().ok_or(Status::NoSettingsFile)?;
        if self.rows.is_empty() {
            return Err(Status::NeedVector);
        }
        let passes = self.sublayers_of_window()?;
        if self.outside.refuse_once(&path) {
            return Err(Status::Failed(crate::outside::refusal(&path, self.lang)));
        }
        let drawn: Vec<String> = self.rows.iter().map(|r| r.key.clone()).collect();
        let mut worked = Vec::new();
        for row in &self.rows {
            if passes.iter().any(|p| p.layer == row.key) {
                worked.push((row.key.clone(), self.layer_params(row)?));
            }
        }
        let old = read_file_up_to(&path, MAX_SETTINGS_BYTES)
            .and_then(|bytes| {
                String::from_utf8(bytes).map_err(|_| format!("{}: not text", path.display()))
            })
            .map_err(Status::Failed)?;
        let (new, read) = vconfig::with_passes(&old, &drawn, &worked, &passes)
            .map_err(|e| Status::Failed(format!("{}: {e}", path.display())))?;
        write_atomic(&path, &new).map_err(Status::Failed)?;
        self.outside.remember(&path);
        self.settings.layers = read.layers;
        self.settings.sublayers = read.sublayers;
        Ok(Status::PassesSaved(passes.len(), name_of(&path)))
    }

    /// Writes the extra passes of the window into the settings file that is open, in place of the ones the file had for the layers of this drawing. A layer with a pass and no `[layer]` section
    /// gets one with the values of its row. Every other line stays; a file that would not read back exactly as meant is not written.
    pub fn save_passes(&mut self) -> bool {
        match self.try_save_passes() {
            Ok(status) => {
                self.status = status;
                true
            }
            Err(status) => {
                self.status = status;
                false
            }
        }
    }

    pub fn set_merge_doubled(&mut self, on: bool) {
        if self.shop.merge_doubled != on {
            self.shop.merge_doubled = on;
            self.mark_stale();
        }
    }

    /// The extra passes as the settings of the work take them; a box that is not a number names its pass.
    pub(crate) fn sublayers_of_window(&self) -> Result<Vec<SubLayer>, Status> {
        let lang = self.lang;
        self.shop
            .passes
            .iter()
            .map(|row| {
                let name = format!("{}/{}", row.layer, row.label);
                let value = |i: usize| {
                    typed(&row.fields[i], &name, lang)
                        .and_then(|v| v.ok_or_else(|| Word::BoxEmptyAt.with(lang, &[&name])))
                };
                let mut params = row.base;
                params.mode = row.mode;
                params.power_percent = value(0).map_err(Status::Failed)?;
                params.speed_mm_min = value(1).map_err(Status::Failed)?;
                params.passes = value(2)
                    .and_then(|v| whole(v, &name, lang))
                    .map_err(Status::Failed)?;
                Ok(SubLayer {
                    layer: row.layer.clone(),
                    label: row.label.clone(),
                    params,
                })
            })
            .collect()
    }

    /// The `max_power` and `max_speed` of the material that is applied hold over what the window works out, as they do on the command line.
    pub(crate) fn material_ceiling(&self, power: f64, speed: f64) -> Result<(), Status> {
        let Some(m) = self
            .material
            .as_deref()
            .and_then(|name| self.materials.as_ref()?.find(name))
        else {
            return Ok(());
        };
        m.check_limits(Some(power), Some(speed))
            .map_err(Status::Failed)
    }

    // ------------------------------------------------------------ the library

    fn measured(&self) -> Result<(String, Measured), String> {
        let r = &self.shop.result;
        let name = match r.name.trim() {
            "" => self
                .material
                .clone()
                .ok_or_else(|| Word::NameMaterial.tr(self.lang).to_string())?,
            name => name.to_string(),
        };
        let (max_power, max_speed) = self.limits().map_err(|s| s.text(self.lang))?;
        let lang = self.lang;
        let (power, speed) = (Msg::Power.tr(lang), Msg::Feed.tr(lang));
        let (passes, gap) = (Msg::Passes.tr(lang), Msg::ResultGap.tr(lang));
        let strips = Msg::ResultStrips.tr(lang);
        let mut m = Measured {
            power: typed(&r.power, power, lang)?,
            speed: typed(&r.speed, speed, lang)?,
            ..Measured::default()
        };
        if let Some(p) = m.power {
            safety::check_power("the power", p, max_power)?;
        }
        if let Some(v) = m.speed {
            safety::check_speed("the speed", v, max_speed)?;
        }
        if let Some(v) = typed(&r.passes, passes, lang)? {
            m.passes = Some(whole(v, passes, lang)?);
        }
        if let Some(gap) = typed(&r.gap, gap, lang)? {
            let n = typed(&r.strips, strips, lang)?
                .ok_or_else(|| Word::StripsEmpty.tr(lang).to_string())?;
            let width = kerf_from_gap(gap, whole(n, strips, lang)?)?;
            m.kerf = Some((width * 1000.0).round() / 1000.0);
        }
        Ok((name, m))
    }

    fn try_record(&mut self) -> Result<Status, String> {
        let armed = self.shop.record_armed.take();
        let (name, m) = self.measured()?;
        let (path, text) = self.materials_text()?;
        let replace = armed.as_ref() == Some(&(name.clone(), m));
        let made = libedit::record(&text, &name, &m, replace)?;
        if !made.clashes.is_empty() {
            let list: Vec<String> = made
                .clashes
                .iter()
                .map(|c| format!("{} {} -> {}", c.key, c.old, c.new))
                .collect();
            self.shop.record_armed = Some((name.clone(), m));
            return Ok(Status::RecordAsk(name, list.join(", ")));
        }
        if made.changed.is_empty() {
            return Ok(Status::RecordUnchanged(name));
        }
        self.materials_written(&path, &made.text)?;
        self.mark_stale();
        Ok(Status::Recorded(name, name_of(&path)))
    }

    /// Writes the result of a test into the library that is open. Values the material has already are not written over until the button is pressed a second time for the same result.
    pub fn record_result(&mut self) -> bool {
        match self.try_record() {
            Ok(status) => {
                let written = matches!(status, Status::Recorded(..));
                self.status = status;
                written
            }
            Err(e) => self.refused(e),
        }
    }

    fn try_merge(&mut self, other: &Path, on_clash: OnClash) -> Result<bool, String> {
        let (path, text) = self.materials_text()?;
        let theirs = libedit::read_text(other)?;
        let made = libedit::merge(&text, &theirs, on_clash)?;
        if made.stopped {
            self.status = Status::MergeAsk(made.clashed.join(", "));
            self.shop.merge_pending = Some((other.to_path_buf(), made.clashed));
            return Ok(false);
        }
        if made.text != text {
            self.materials_written(&path, &made.text)?;
            self.mark_stale();
        }
        let replaced = if on_clash == OnClash::TakeTheirs {
            made.clashed.len()
        } else {
            0
        };
        self.shop.merge_pending = None;
        self.status = Status::Merged(made.added.len(), replaced, name_of(&path));
        Ok(true)
    }

    /// Brings another library into the one that is open. When both have a material with other values nothing is written and the window asks which stays.
    pub fn merge_library(&mut self, other: &Path) -> bool {
        self.shop.merge_pending = None;
        match self.try_merge(other, OnClash::Stop) {
            // a merge that waits for the person has chosen its file: the window of files may close
            Ok(_) => true,
            Err(e) => self.refused(e),
        }
    }

    /// The answer to the question of a merge that waits.
    pub fn merge_resolve(&mut self, take_theirs: bool) -> bool {
        let Some((other, _)) = self.shop.merge_pending.clone() else {
            return false;
        };
        let on_clash = if take_theirs {
            OnClash::TakeTheirs
        } else {
            OnClash::KeepMine
        };
        match self.try_merge(&other, on_clash) {
            Ok(done) => done,
            Err(e) => self.refused(e),
        }
    }

    /// The answer that keeps both: what comes in is added under a name of its own.
    pub fn merge_keep_both(&mut self) -> bool {
        let Some((other, _)) = self.shop.merge_pending.clone() else {
            return false;
        };
        match self.try_merge(&other, OnClash::KeepBoth) {
            Ok(done) => done,
            Err(e) => self.refused(e),
        }
    }

    pub fn merge_cancel(&mut self) {
        if self.shop.merge_pending.take().is_some() {
            self.status = Status::Ready;
        }
    }
}

// ---------------------------------------------------------------- the material tests kept on the server
//
// The window reads and adds the results of material tests of the server, the same ones as `server material-tests` and `material-test-add`. Nothing is asked of the server by itself: a request leaves
// when the person presses a button, and it runs apart so that the window does not stop. A result can be written into the boxes of a layer of the table; nothing is sent and nothing moves.

/// The kinds of a material test the server keeps.
pub const TEST_KINDS: [&str; 4] = ["power_speed", "interval", "kerf", "cut"];

/// The longest material or machine of a test and the longest note the server takes (characters).
const TEST_LABEL: usize = 80;
const TEST_NOTE: usize = 500;

/// The boxes of a new test, in the order of [`TestsPane::form`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestBox {
    Material,
    Thickness,
    Power,
    Speed,
    Passes,
    Interval,
    Kerf,
    Machine,
    Note,
}

/// What a request came to: the line of the test that was kept (when one was added) and the list, or why there is none.
#[derive(Debug, Clone)]
struct TestsAnswer {
    kept: Option<String>,
    list: Result<Vec<MaterialTest>, String>,
}

/// What the window keeps for the material tests of the server.
#[derive(Debug, Clone, Default)]
pub struct TestsPane {
    /// Only the tests of this material are asked for; empty for all.
    pub filter: String,
    /// The tests of the last reading, the newest first.
    pub tests: Vec<MaterialTest>,
    /// The test that is looked at, as its place in the list.
    pub chosen: Option<usize>,
    /// The row of the table of layers that is chosen.
    pub row: usize,
    /// The kind of the new test, as its place in [`TEST_KINDS`].
    pub kind: usize,
    /// The boxes of a new test, in the order of [`TestBox`].
    pub form: [String; 9],
    /// What the last action said, one line each.
    pub notes: Vec<String>,
    /// The last action was refused.
    pub refused: bool,
    /// The request that is under way.
    waiting: Option<Arc<Mutex<Option<TestsAnswer>>>>,
}

const T_READ: [&str; 8] = [
    "{0} test(s) read from the server",
    "{0} prueba(s) leídas del servidor",
    "{0} Test(s) vom Server gelesen",
    "{0} essai(s) lus sur le serveur",
    "{0} prova/e letta/e dal server",
    "サーバーから {0} 件のテストを読み込みました",
    "已从服务器读取 {0} 条测试",
    "{0} ensaio(s) lidos do servidor",
];

const T_KEPT: [&str; 8] = [
    "kept on the server: {0}",
    "guardada en el servidor: {0}",
    "auf dem Server gespeichert: {0}",
    "conservé sur le serveur : {0}",
    "conservata sul server: {0}",
    "サーバーに保存しました: {0}",
    "已保存到服务器:{0}",
    "guardado no servidor: {0}",
];

const T_BUSY: [&str; 8] = [
    "a request is under way: wait for it",
    "hay una petición en marcha: espere a que termine",
    "eine Anfrage läuft: bitte warten",
    "une requête est en cours : attendez-la",
    "c'è una richiesta in corso: attendere",
    "通信中です。完了をお待ちください",
    "有请求正在进行,请等待",
    "há um pedido em curso: aguarde",
];

const T_LOST: [&str; 8] = [
    "the request ended without an answer",
    "la petición ha terminado sin respuesta",
    "die Anfrage endete ohne Antwort",
    "la requête s'est terminée sans réponse",
    "la richiesta è terminata senza risposta",
    "応答のないまま通信が終了しました",
    "请求结束但没有回应",
    "o pedido terminou sem resposta",
];

const T_BOX: [&str; 8] = [
    "the box {0} is not a value the server takes ({1}); nothing was sent",
    "la casilla {0} no tiene un valor que el servidor admita ({1}); no se ha enviado nada",
    "das Feld {0} hat keinen Wert, den der Server annimmt ({1}); nichts wurde gesendet",
    "la case {0} n'a pas une valeur acceptée par le serveur ({1}) ; rien n'a été envoyé",
    "la casella {0} non ha un valore accettato dal server ({1}); non è stato inviato nulla",
    "{0} の値はサーバーが受け付けません({1})。何も送信していません",
    "输入框 {0} 的值服务器不接受({1});未发送任何内容",
    "a caixa {0} não tem um valor que o servidor aceite ({1}); nada foi enviado",
];

const T_NONE: [&str; 8] = [
    "choose a test of the list first",
    "elija antes una prueba de la lista",
    "zuerst einen Test aus der Liste wählen",
    "choisissez d'abord un essai de la liste",
    "scegliere prima una prova dall'elenco",
    "先に一覧からテストを選んでください",
    "请先从列表中选择一条测试",
    "escolha primeiro um ensaio da lista",
];

const T_NO_LAYER: [&str; 8] = [
    "there is no layer in the table: open a drawing first",
    "no hay ninguna capa en la tabla: abra antes un dibujo",
    "keine Ebene in der Tabelle: zuerst eine Zeichnung öffnen",
    "aucun calque dans la table : ouvrez d'abord un dessin",
    "nessun livello nella tabella: aprire prima un disegno",
    "表にレイヤーがありません。先に図面を開いてください",
    "表中没有图层:请先打开图纸",
    "não há nenhuma camada na tabela: abra primeiro um desenho",
];

const T_INCOMPLETE: [&str; 8] = [
    "the test has no usable power, speed and passes; nothing was written",
    "la prueba no tiene potencia, velocidad y pasadas utilizables; no se ha escrito nada",
    "der Test hat keine brauchbaren Werte für Leistung, Geschwindigkeit und Durchgänge; nichts geschrieben",
    "l'essai n'a pas de puissance, de vitesse et de passes utilisables ; rien n'a été écrit",
    "la prova non ha potenza, velocità e passate utilizzabili; non è stato scritto nulla",
    "テストに使える出力・速度・回数がありません。何も書き込んでいません",
    "该测试没有可用的功率、速度和次数;未写入任何内容",
    "o ensaio não tem potência, velocidade e passagens utilizáveis; nada foi escrito",
];

const T_NOT_WRITTEN: [&str; 8] = [
    "nothing was written:",
    "no se ha escrito nada:",
    "nichts wurde geschrieben:",
    "rien n'a été écrit :",
    "non è stato scritto nulla:",
    "何も書き込んでいません:",
    "未写入任何内容:",
    "nada foi escrito:",
];

const T_APPLIED: [&str; 8] = [
    "layer {0}: power {1} %, speed {2} mm/min, passes {3}, from test {4}. The mode of the layer is not changed; nothing was sent and nothing moved",
    "capa {0}: potencia {1} %, velocidad {2} mm/min, pasadas {3}, de la prueba {4}. El modo de la capa no cambia; no se ha enviado ni movido nada",
    "Ebene {0}: Leistung {1} %, Geschwindigkeit {2} mm/min, Durchgänge {3}, aus Test {4}. Der Modus der Ebene bleibt; nichts wurde gesendet oder bewegt",
    "calque {0} : puissance {1} %, vitesse {2} mm/min, passes {3}, de l'essai {4}. Le mode du calque ne change pas ; rien n'a été envoyé ni déplacé",
    "livello {0}: potenza {1} %, velocità {2} mm/min, passate {3}, dalla prova {4}. Il modo del livello non cambia; nulla è stato inviato o mosso",
    "レイヤー {0}: 出力 {1} %、速度 {2} mm/min、回数 {3}(テスト {4})。レイヤーのモードは変えず、何も送信・移動していません",
    "图层 {0}:功率 {1} %,速度 {2} mm/min,次数 {3},来自测试 {4}。图层模式不变;未发送任何内容,也没有任何移动",
    "camada {0}: potência {1} %, velocidade {2} mm/min, passagens {3}, do ensaio {4}. O modo da camada não muda; nada foi enviado nem movido",
];

const T_CHECK: [&str; 8] = [
    "a result kept on the server is not checked here: try it on a scrap first",
    "un resultado guardado en el servidor no está comprobado aquí: pruébelo antes en un retal",
    "ein auf dem Server gespeichertes Ergebnis ist hier nicht geprüft: zuerst an einem Reststück probieren",
    "un résultat conservé sur le serveur n'est pas vérifié ici : essayez-le d'abord sur une chute",
    "un risultato conservato sul server non è verificato qui: provarlo prima su uno scarto",
    "サーバーに保存された結果はここでは検証されていません。先に端材で試してください",
    "服务器上保存的结果在此未经验证:请先在废料上试验",
    "um resultado guardado no servidor não está verificado aqui: experimente-o primeiro num retalho",
];

const T_INTERVAL: [&str; 8] = [
    "the interval of the test, {0} mm, is written as the hatch spacing of the layer",
    "el intervalo de la prueba, {0} mm, se escribe como separación del relleno de la capa",
    "der Linienabstand des Tests, {0} mm, wird als Schraffurabstand der Ebene geschrieben",
    "l'intervalle de l'essai, {0} mm, est écrit comme espacement du remplissage du calque",
    "l'intervallo della prova, {0} mm, è scritto come spaziatura del riempimento del livello",
    "テストの線間隔 {0} mm をレイヤーのハッチ間隔に書き込みました",
    "测试的线间距 {0} mm 已写为图层的填充间距",
    "o intervalo do ensaio, {0} mm, é escrito como espaçamento do preenchimento da camada",
];

const T_KERF: [&str; 8] = [
    "the beam width of the test, {0} mm, is written as the kerf of the layer",
    "el ancho de haz de la prueba, {0} mm, se escribe como ancho de haz de la capa",
    "die Strahlbreite des Tests, {0} mm, wird als Strahlbreite der Ebene geschrieben",
    "la largeur du faisceau de l'essai, {0} mm, est écrite comme largeur du faisceau du calque",
    "la larghezza del fascio della prova, {0} mm, è scritta come larghezza del fascio del livello",
    "テストのビーム幅 {0} mm をレイヤーのビーム幅に書き込みました",
    "测试的光束宽度 {0} mm 已写为图层的光束宽度",
    "a largura do feixe do ensaio, {0} mm, é escrita como largura do feixe da camada",
];

/// A number typed in a box, above `above` and up to `up_to`.
fn test_number(text: &str, above: f64, up_to: f64) -> Option<f64> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v > above && *v <= up_to)
}

/// A text the server takes: from 1 to `longest` characters and no control character.
fn test_label(text: &str, longest: usize) -> Option<&str> {
    let t = text.trim();
    let fits = (1..=longest).contains(&t.chars().count()) && !t.chars().any(char::is_control);
    fits.then_some(t)
}

impl Window {
    fn tests_say(&mut self, refused: bool, notes: Vec<String>) -> bool {
        self.tests_pane.refused = refused;
        self.tests_pane.notes = notes;
        !refused
    }

    fn tests_refuse(&mut self, why: String) -> bool {
        self.tests_say(true, vec![why])
    }

    /// A request to the server is under way.
    pub fn tests_busy(&self) -> bool {
        self.tests_pane.waiting.is_some()
    }

    /// A connection to the server of the settings, or `None` with the reason in the notes.
    fn tests_connection(&mut self) -> Option<Conn> {
        if self.tests_busy() {
            self.tests_refuse(word(&T_BUSY, self.lang).to_string());
            return None;
        }
        let client = self.server_client();
        if client.is_none() {
            let why = self.status.text(self.lang);
            self.tests_refuse(why);
        }
        client.map(|c| c.connect())
    }

    /// Reads the list from the server (the button of the window).
    pub fn tests_load(&mut self) -> bool {
        match self.tests_connection() {
            Some(conn) => self.tests_load_over(conn),
            None => false,
        }
    }

    /// As `tests_load`, over a connection already made (a server in memory for the tests).
    pub fn tests_load_over(&mut self, conn: Conn) -> bool {
        self.tests_request(conn, None)
    }

    fn tests_request(&mut self, mut conn: Conn, body: Option<String>) -> bool {
        if self.tests_busy() {
            return self.tests_refuse(word(&T_BUSY, self.lang).to_string());
        }
        let slot = Arc::new(Mutex::new(None));
        let answer = slot.clone();
        let filter = self.tests_pane.filter.trim().to_string();
        thread::spawn(move || {
            let kept = body.map(|b| conn.add_material_test(&b));
            let done = match kept {
                Some(Err(e)) => TestsAnswer {
                    kept: None,
                    list: Err(e.text),
                },
                kept => TestsAnswer {
                    kept: kept.and_then(Result::ok),
                    list: conn
                        .material_test_list((!filter.is_empty()).then_some(filter.as_str()))
                        .map_err(|e| e.text),
                },
            };
            if let Ok(mut place) = answer.lock() {
                *place = Some(done);
            }
        });
        self.tests_pane.waiting = Some(slot);
        self.tests_say(false, Vec::new())
    }

    /// Takes the answer of the request when it is there (the window calls it every frame; it asks nothing of the server). `true` while it is still waited for.
    pub fn tests_poll(&mut self) -> bool {
        let Some(slot) = &self.tests_pane.waiting else {
            return false;
        };
        // counted before the place is looked at: once the thread is gone, the place does not change
        let gone = Arc::strong_count(slot) == 1;
        let answer = slot.lock().ok().and_then(|mut place| place.take());
        let Some(answer) = answer else {
            if gone {
                self.tests_pane.waiting = None;
                self.tests_refuse(word(&T_LOST, self.lang).to_string());
                return false;
            }
            return true;
        };
        self.tests_pane.waiting = None;
        let mut notes = Vec::new();
        if let Some(line) = &answer.kept {
            notes.push(word(&T_KEPT, self.lang).replace("{0}", line));
        }
        match answer.list {
            Ok(list) => {
                notes.push(word(&T_READ, self.lang).replace("{0}", &list.len().to_string()));
                self.tests_pane.tests = list;
                self.tests_pane.chosen = None;
                self.tests_say(false, notes);
            }
            Err(e) => {
                notes.push(e);
                self.tests_say(true, notes);
            }
        }
        false
    }

    /// The JSON of the new test from its boxes, within what the server takes; `None` with the box that is wrong in the notes.
    fn tests_body(&mut self) -> Option<String> {
        match self.tests_body_of() {
            Ok(body) => Some(body),
            Err((name, range)) => {
                let why = word(&T_BOX, self.lang)
                    .replace("{0}", name)
                    .replace("{1}", range);
                self.tests_refuse(why);
                None
            }
        }
    }

    fn tests_body_of(&self) -> Result<String, (&'static str, &'static str)> {
        let pane = &self.tests_pane;
        let typed = |b: TestBox| pane.form[b as usize].trim();
        let Some(material) = test_label(typed(TestBox::Material), TEST_LABEL) else {
            return Err(("material", "1-80"));
        };
        let kind = TEST_KINDS.get(pane.kind).ok_or(("kind", "0-3"))?;
        let mut body = format!("{{\"material\":{},\"kind\":\"{kind}\"", quote(material));
        for (b, key, above, up_to, range, needed) in [
            (
                TestBox::Thickness,
                "thickness_mm",
                0.0,
                200.0,
                ">0-200",
                false,
            ),
            (TestBox::Power, "power_pct", 0.0, 100.0, ">0-100", true),
            (
                TestBox::Speed,
                "speed_mm_min",
                0.0,
                100_000.0,
                ">0-100000",
                true,
            ),
            (TestBox::Passes, "passes", 0.0, 100.0, "1-100", true),
            (TestBox::Interval, "interval_mm", 0.0, 10.0, ">0-10", false),
            (TestBox::Kerf, "kerf_mm", 0.0, 5.0, ">0-5", false),
        ] {
            let text = typed(b);
            if text.is_empty() && !needed {
                continue;
            }
            let value = test_number(text, above, up_to)
                .filter(|v| b != TestBox::Passes || v.fract() == 0.0)
                .ok_or((key, range))?;
            body.push_str(&format!(",\"{key}\":{value}"));
        }
        for (b, key, longest, range) in [
            (TestBox::Machine, "machine", TEST_LABEL, "1-80"),
            (TestBox::Note, "note", TEST_NOTE, "1-500"),
        ] {
            let text = typed(b);
            if !text.is_empty() {
                let t = test_label(text, longest).ok_or((key, range))?;
                body.push_str(&format!(",\"{key}\":{}", quote(t)));
            }
        }
        body.push('}');
        Ok(body)
    }

    /// Keeps the new test of the boxes on the server (the button of the window) and reads the list again.
    pub fn tests_add(&mut self) -> bool {
        // the boxes are looked at before a connection is made
        if self.tests_body().is_none() {
            return false;
        }
        match self.tests_connection() {
            Some(conn) => self.tests_add_over(conn),
            None => false,
        }
    }

    /// As `tests_add`, over a connection already made (a server in memory for the tests).
    pub fn tests_add_over(&mut self, conn: Conn) -> bool {
        match self.tests_body() {
            Some(body) => self.tests_request(conn, Some(body)),
            None => false,
        }
    }

    /// Writes the power, the speed and the passes of the chosen test into the boxes of a layer of the table, and its interval (the spacing of the hatch) and beam width when it has them. A value
    /// over a limit of the machine or of the material, or that a layer does not take, is refused, never lowered, and then nothing is written. Nothing is sent and nothing moves.
    pub fn tests_apply(&mut self, at: usize) -> bool {
        let lang = self.lang;
        let pane = &self.tests_pane;
        let Some(test) = pane.chosen.and_then(|i| pane.tests.get(i)).cloned() else {
            return self.tests_refuse(word(&T_NONE, lang).to_string());
        };
        let Some(row) = self.rows.get(at).cloned() else {
            return self.tests_refuse(word(&T_NO_LAYER, lang).to_string());
        };
        let (Some(power), Some(speed), Some(passes)) = (
            test.power_pct.filter(|v| v.is_finite() && *v > 0.0),
            test.speed_mm_min.filter(|v| v.is_finite() && *v > 0.0),
            test.passes
                .filter(|v| v.fract() == 0.0 && (1.0..=1000.0).contains(v)),
        ) else {
            return self.tests_refuse(word(&T_INCOMPLETE, lang).to_string());
        };
        let mut trial = row;
        trial.fields[LayerField::Power as usize] = power.to_string();
        trial.fields[LayerField::Speed as usize] = speed.to_string();
        trial.fields[LayerField::Passes as usize] = passes.to_string();
        let mut extra = Vec::new();
        for (field, value, said) in [
            (LayerField::HatchSpacing, test.interval_mm, &T_INTERVAL),
            (LayerField::Kerf, test.kerf_mm, &T_KERF),
        ] {
            if let Some(v) = value {
                trial.fields[field as usize] = v.to_string();
                extra.push(word(said, lang).replace("{0}", &v.to_string()));
            }
        }
        let checked = self
            .limits()
            .map_err(|e| e.text(lang))
            .and_then(|(max_power, max_speed)| {
                safety::check_power("power", power, max_power)?;
                safety::check_speed("speed", speed, max_speed)
            })
            .and_then(|()| {
                let p = self.layer_params(&trial).map_err(|e| e.text(lang))?;
                p.validate(self.settings.machine.max_passes)?;
                self.material_ceiling(power, speed)
                    .map_err(|e| e.text(lang))
            });
        if let Err(e) = checked {
            return self.tests_refuse(format!("{} {e}", word(&T_NOT_WRITTEN, lang)));
        }
        let key = trial.key.clone();
        self.rows[at] = trial;
        self.mark_stale();
        let mut applied = word(&T_APPLIED, lang).to_string();
        for (i, value) in [
            key,
            power.to_string(),
            speed.to_string(),
            passes.to_string(),
            test.id.clone(),
        ]
        .iter()
        .enumerate()
        {
            applied = applied.replace(&format!("{{{i}}}"), value);
        }
        let mut notes = vec![applied, word(&T_CHECK, lang).to_string()];
        if !extra.is_empty() {
            notes.push(extra.join("; "));
        }
        self.tests_say(false, notes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::server::sim::LaserSim;
    use crate::window::LayerRow;

    fn over(sim: &LaserSim) -> Conn {
        let link = crate::linkpane::link_settings(&crate::vconfig::ServerSettings {
            server_address: "10.0.0.1:18200".into(),
            server_token: "op".into(),
            server_machine: "laser-1".into(),
            ..crate::vconfig::ServerSettings::default()
        });
        let inner = eh3d_serverclient::Client::new(link, Box::new(sim.clone()));
        Conn::over(inner, "laser-1", eh3d_serverclient::Lang::En)
    }

    fn wait(w: &mut Window) {
        while w.tests_poll() {
            thread::yield_now();
        }
    }

    fn typed(w: &mut Window, b: TestBox, text: &str) {
        w.tests_pane.form[b as usize] = text.to_string();
    }

    fn filled() -> Window {
        let mut w = Window::new(Lang::En);
        typed(&mut w, TestBox::Material, "birch");
        typed(&mut w, TestBox::Power, "35");
        typed(&mut w, TestBox::Speed, "400");
        typed(&mut w, TestBox::Passes, "2");
        w.tests_pane.kind = 3;
        w
    }

    fn with_layer() -> Window {
        let mut w = filled();
        w.rows = vec![LayerRow::new("red", 1, &w.settings.params_for("red"))];
        w.tests_pane.tests = vec![MaterialTest {
            id: "rc-1".into(),
            power_pct: Some(35.0),
            speed_mm_min: Some(400.0),
            passes: Some(2.0),
            ..MaterialTest::default()
        }];
        w.tests_pane.chosen = Some(0);
        w
    }

    #[test]
    fn a_new_test_is_added_from_the_boxes_and_the_list_is_read_back() {
        let sim = LaserSim::new("op", "adm");
        let mut w = filled();
        assert!(w.tests_add_over(over(&sim)), "{:?}", w.tests_pane.notes);
        wait(&mut w);
        assert!(!w.tests_pane.refused, "{:?}", w.tests_pane.notes);
        assert_eq!(w.tests_pane.tests.len(), 1);
        assert_eq!(w.tests_pane.tests[0].material, "birch");
        assert_eq!(w.tests_pane.tests[0].kind, "cut");
        assert!(w.tests_pane.notes[0].contains("rc-1"));
        // reading again only reads
        let posts = |sim: &LaserSim| sim.seen().iter().filter(|r| r.starts_with("POST")).count();
        w.tests_pane.filter = "birch".into();
        assert!(w.tests_load_over(over(&sim)));
        wait(&mut w);
        assert_eq!(posts(&sim), 1);
        assert!(sim
            .seen()
            .contains(&"GET /api/v1/laser/material-tests?material=birch".to_string()));
    }

    #[test]
    fn a_box_the_server_does_not_take_sends_nothing() {
        for (b, text) in [
            (TestBox::Material, ""),
            (TestBox::Power, "101"),
            (TestBox::Power, "0"),
            (TestBox::Speed, "fast"),
            (TestBox::Passes, "1.5"),
            (TestBox::Kerf, "6"),
            (TestBox::Thickness, "-1"),
        ] {
            let sim = LaserSim::new("op", "adm");
            let mut w = filled();
            typed(&mut w, b, text);
            assert!(!w.tests_add_over(over(&sim)), "{b:?} {text}");
            assert!(w.tests_pane.refused);
            assert!(sim.seen().is_empty());
        }
    }

    #[test]
    fn a_test_goes_into_a_layer_only_within_the_limits() {
        let mut w = with_layer();
        let mode = w.rows[0].mode;
        assert!(w.tests_apply(0), "{:?}", w.tests_pane.notes);
        assert_eq!(w.rows[0].fields[LayerField::Power as usize], "35");
        assert_eq!(w.rows[0].fields[LayerField::Speed as usize], "400");
        assert_eq!(w.rows[0].fields[LayerField::Passes as usize], "2");
        assert_eq!(w.rows[0].mode, mode);
        // a value over a limit is refused and not lowered
        for (power, speed, passes) in [
            (101.0, 400.0, 2.0),
            (35.0, 99_000.0, 2.0),
            (35.0, 400.0, 99.0),
        ] {
            let mut w = with_layer();
            let before = w.rows[0].clone();
            let t = &mut w.tests_pane.tests[0];
            (t.power_pct, t.speed_mm_min, t.passes) = (Some(power), Some(speed), Some(passes));
            assert!(!w.tests_apply(0), "{power} {speed} {passes}");
            assert_eq!(w.rows[0], before);
        }
    }

    #[test]
    fn the_interval_and_the_beam_width_of_a_test_go_into_the_layer() {
        let mut w = with_layer();
        let t = &mut w.tests_pane.tests[0];
        (t.interval_mm, t.kerf_mm) = (Some(0.12), Some(0.18));
        assert!(w.tests_apply(0), "{:?}", w.tests_pane.notes);
        assert_eq!(w.rows[0].fields[LayerField::HatchSpacing as usize], "0.12");
        assert_eq!(w.rows[0].fields[LayerField::Kerf as usize], "0.18");
        assert!(
            w.tests_pane
                .notes
                .iter()
                .any(|n| n.contains("0.12") && n.contains("0.18")),
            "{:?}",
            w.tests_pane.notes
        );
        // a test without them leaves the boxes of the layer as they are
        let mut w = with_layer();
        let before = w.rows[0].clone();
        assert!(w.tests_apply(0), "{:?}", w.tests_pane.notes);
        for f in [LayerField::HatchSpacing, LayerField::Kerf] {
            assert_eq!(w.rows[0].fields[f as usize], before.fields[f as usize]);
        }
        // a value the layer does not take is refused, and then nothing is written
        for (interval, kerf) in [(Some(-1.0), None), (None, Some(500.0))] {
            let mut w = with_layer();
            let before = w.rows[0].clone();
            let t = &mut w.tests_pane.tests[0];
            (t.interval_mm, t.kerf_mm) = (interval, kerf);
            assert!(!w.tests_apply(0), "{interval:?} {kerf:?}");
            assert_eq!(w.rows[0], before);
        }
    }

    #[test]
    fn a_test_without_its_values_or_without_a_layer_writes_nothing() {
        let mut w = with_layer();
        w.tests_pane.tests[0].passes = None;
        let before = w.rows[0].clone();
        assert!(!w.tests_apply(0));
        assert_eq!(w.rows[0], before);
        assert!(!w.tests_apply(5));
        w.tests_pane.chosen = None;
        assert!(!w.tests_apply(0));
    }
}
