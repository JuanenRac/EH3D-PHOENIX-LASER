// =============================================================================
// EH3D-PHOENIX-LASER - src/vconfig.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The settings of the work with vector drawings, kept in a plain text file so that nothing that was tuned lives in the code: the limits of the readers, how a file is read, how the
//! cuts are ordered, the machine (full power, overscan, travel speed, the bed) and the settings of each layer or colour (cut or engrave, power, speed, passes, the step of the focus,
//! the width of the beam, the tabs and the hatch).
//!
//! The file is a list of `key = value` lines in sections (`[limits]`, `[read]`, `[order]`, `[offset]`, `[hatch]`, `[machine]`, `[defaults]` and one `[layer NAME]` for each layer or
//! colour); a line that starts with `#` or `;` is a note. A key that is not known is an error that names its line: a typing mistake never changes nothing silently.

use crate::guard::{Interlocks, Zone, ZoneKind, MAX_ZONES};
use crate::job::{Anchor, JobSettings};
use crate::lasermode::LaserMode;
use crate::live::LiveSettings;
use crate::safety::LaserClass;
use crate::sublayers::{SubLayer, MAX_SUBLAYERS};
use crate::tone::Tone;
use crate::vector::{GroupBy, Limits, Pt, ReadOptions};
use std::path::Path;

/// The largest settings file that is read.
pub const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

/// The most layers a settings file may describe.
pub const MAX_LAYERS: usize = 256;

/// The most machine profiles a settings file may describe.
pub const MAX_PROFILES: usize = 64;

/// The longest name of a profile.
pub const MAX_PROFILE_NAME_CHARS: usize = 80;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerMode {
    /// Follow the contours with the laser.
    Cut,
    /// Fill the closed shapes with lines (hatch) and follow the open ones.
    Engrave,
    Skip,
}

impl LayerMode {
    pub fn from_word(word: &str) -> Option<LayerMode> {
        match word.trim().to_ascii_lowercase().as_str() {
            "cut" => Some(LayerMode::Cut),
            "engrave" => Some(LayerMode::Engrave),
            "skip" | "off" => Some(LayerMode::Skip),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            LayerMode::Cut => "cut",
            LayerMode::Engrave => "engrave",
            LayerMode::Skip => "skip",
        }
    }
}

/// On which side of the line the beam travels, so that the width of the beam (the kerf) does not change the size of the piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KerfSide {
    /// The beam follows the line.
    None,
    /// The piece keeps its size: the beam goes outside the outline of a piece and inside the outline of a hole.
    Auto,
    /// Always inside every closed contour.
    Inside,
    /// Always outside every closed contour.
    Outside,
}

impl KerfSide {
    pub fn from_word(word: &str) -> Option<KerfSide> {
        match word.trim().to_ascii_lowercase().as_str() {
            "none" | "off" => Some(KerfSide::None),
            "auto" => Some(KerfSide::Auto),
            "inside" | "in" => Some(KerfSide::Inside),
            "outside" | "out" => Some(KerfSide::Outside),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            KerfSide::None => "none",
            KerfSide::Auto => "auto",
            KerfSide::Inside => "inside",
            KerfSide::Outside => "outside",
        }
    }
}

/// What is done with the shapes of one layer or colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerParams {
    pub mode: LayerMode,
    /// A percent of full power, more than 0 and at most 100.
    pub power_percent: f64,
    pub speed_mm_min: f64,
    pub passes: u32,
    /// How far the focus moves on at each pass (mm; the Z axis goes by this much, a negative value goes down). 0 leaves it where it is.
    pub focus_step_mm: f64,
    /// The width of the beam (mm); the line is moved by half of it to the side `kerf_side` says.
    pub kerf_mm: f64,
    pub kerf_side: KerfSide,
    /// Bridges that are left uncut on the outline of a piece so that it does not fall (0 for none).
    pub tabs: u32,
    pub tab_width_mm: f64,
    /// Perforation of a cut: the length that is burnt (mm), 0 for a line cut whole.
    pub perf_cut_mm: f64,
    /// Perforation of a cut: the bridge that is left after each burnt length (mm).
    pub perf_gap_mm: f64,
    /// The angle of the lines of the hatch, in degrees.
    pub hatch_angle_deg: f64,
    pub hatch_spacing_mm: f64,
    /// The shapes are filled a second time with lines at right angles to the first ones (a cross hatch), in every pass.
    pub hatch_cross: bool,
    /// The layers are done in this order (the lowest first); engraving always comes before cutting.
    pub order: i32,
    /// The air assist blows while this layer is worked; it is written only when `air_command` of `[machine]` says which word the machine takes.
    pub air: bool,
}

impl Default for LayerParams {
    fn default() -> Self {
        LayerParams {
            mode: LayerMode::Cut,
            power_percent: 50.0,
            speed_mm_min: 600.0,
            passes: 1,
            focus_step_mm: 0.0,
            kerf_mm: 0.0,
            kerf_side: KerfSide::None,
            tabs: 0,
            tab_width_mm: 1.0,
            perf_cut_mm: 0.0,
            perf_gap_mm: 0.0,
            hatch_angle_deg: 0.0,
            hatch_spacing_mm: 0.1,
            hatch_cross: false,
            order: 0,
            air: false,
        }
    }
}

impl LayerParams {
    /// Checks the values the way the engraving checks its own: a number outside its range is an error that names it.
    pub fn validate(&self, max_passes: u32) -> Result<(), String> {
        let range = |name: &str, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!("{name} is {v}: it must be from {lo} to {hi}"))
            }
        };
        if self.mode == LayerMode::Skip {
            return Ok(());
        }
        range("power", self.power_percent, 0.001, 100.0)?;
        range("speed", self.speed_mm_min, 1.0, 30_000.0)?;
        range("focus_step", self.focus_step_mm, -20.0, 20.0)?;
        range("kerf", self.kerf_mm, 0.0, 5.0)?;
        range("tab_width", self.tab_width_mm, 0.0, 100.0)?;
        range("perf_cut", self.perf_cut_mm, 0.0, 100.0)?;
        range("perf_gap", self.perf_gap_mm, 0.0, 100.0)?;
        let (cut, gap) = (self.perf_cut_mm, self.perf_gap_mm);
        if (cut != 0.0 || gap != 0.0) && (cut < 0.1 || gap < 0.1) {
            return Err(format!(
                "perf_cut is {cut} and perf_gap is {gap}: a perforation needs both, from 0.1 mm each (0 and 0 for none)"
            ));
        }
        range("hatch_angle", self.hatch_angle_deg, -360.0, 360.0)?;
        range("hatch_spacing", self.hatch_spacing_mm, 0.01, 5.0)?;
        if self.passes == 0 || self.passes > max_passes {
            return Err(format!(
                "passes is {}: it must be from 1 to {max_passes}",
                self.passes
            ));
        }
        if self.tabs > 100 {
            return Err(format!("tabs is {}: it must be from 0 to 100", self.tabs));
        }
        if self.focus_step_mm.abs() * f64::from(self.passes - 1) > 100.0 {
            return Err("the focus would move more than 100 mm over the passes".to_string());
        }
        Ok(())
    }
}

/// The colours of the preview of the window (`preview_theme` of `[machine]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreviewTheme {
    #[default]
    Normal,
    /// For orange goggles against a 450 nm diode: no blue.
    Goggles450,
}

/// The laser and its bed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Machine {
    /// The spindle value that is full power for the controller (`$30` of GRBL).
    pub s_max: u32,
    /// How far the head runs past the end of a hatch line, so that it is at speed when the laser is on.
    pub overscan_mm: f64,
    /// The speed of the moves with the laser off, only to estimate the time.
    pub rapid_mm_min: f64,
    /// The optical power of the laser at full power, in watts; 0 when it is not known (the energy of a layer is then not worked out).
    pub laser_watts: f64,
    /// Where the lower left corner of the work goes.
    pub origin: Pt,
    /// Where the focus (Z) is for the first pass.
    pub focus_z_mm: f64,
    /// The size of the bed, when it is known; the work may not go outside of it.
    pub bed_mm: Option<Pt>,
    /// The most passes a layer may ask for.
    pub max_passes: u32,
    /// The limit of power, as a percent of full power: a layer that asks for more is an error, never lowered without a word.
    pub max_power_percent: f64,
    /// The limit of speed (mm/min): a layer or a command that asks for more is an error, never lowered without a word.
    pub max_speed_mm_min: f64,
    /// Dynamic power (`m4`) or constant power (`m3`) in the programs that are written; `m3` needs `overscan_mm` for its run-ups.
    pub laser_mode: LaserMode,
    /// The colours of the preview of the window.
    pub preview_theme: PreviewTheme,
    /// The class of the laser as its maker states it, for the report; `None` when it is not said.
    pub laser_class: Option<LaserClass>,
    /// The word that turns the air assist on (7 for `M7`, 8 for `M8`); `None`, the default, writes no air word in any program.
    pub air_command: Option<u8>,
}

impl Default for Machine {
    fn default() -> Self {
        Machine {
            s_max: 1000,
            overscan_mm: 2.0,
            rapid_mm_min: 6000.0,
            laser_watts: 0.0,
            origin: (0.0, 0.0),
            focus_z_mm: 0.0,
            bed_mm: None,
            max_passes: 50,
            max_power_percent: crate::safety::DEFAULT_MAX_POWER_PERCENT,
            max_speed_mm_min: crate::safety::DEFAULT_MAX_SPEED_MM_MIN,
            laser_mode: LaserMode::Dynamic,
            preview_theme: PreviewTheme::Normal,
            laser_class: None,
            air_command: None,
        }
    }
}

/// A machine and laser that the person owns (`[profile NAME]`): its travel, its limits and its full-power value. A person with two machines, or a laser module that is changed for
/// another, keeps one profile for each in the same file and picks one with `profile = NAME` in `[machine]` or `--profile NAME`. What a profile leaves out stays as `[machine]` says.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Profile {
    /// The name, in lower case.
    pub name: String,
    /// The travel of the machine in X (mm): the width of the bed.
    pub travel_x_mm: Option<f64>,
    /// The travel of the machine in Y (mm): the depth of the bed.
    pub travel_y_mm: Option<f64>,
    /// The limit of power, as a percent of full power.
    pub max_power_percent: Option<f64>,
    /// The limit of speed (mm/min).
    pub max_speed_mm_min: Option<f64>,
    /// The spindle value that is full power for the controller.
    pub s_max: Option<u32>,
    /// The optical power of the laser at full power, in watts.
    pub laser_watts: Option<f64>,
    /// Dynamic or constant power.
    pub laser_mode: Option<LaserMode>,
    /// The class of the laser.
    pub laser_class: Option<LaserClass>,
}

impl Profile {
    /// The machine with what the profile says over it: the profile is the machine, so it wins over `[machine]`, and the options of the command line win over both.
    pub fn apply_to(&self, m: &mut Machine) {
        if let (Some(x), Some(y)) = (self.travel_x_mm, self.travel_y_mm) {
            m.bed_mm = Some((x, y));
        }
        m.max_power_percent = self.max_power_percent.unwrap_or(m.max_power_percent);
        m.max_speed_mm_min = self.max_speed_mm_min.unwrap_or(m.max_speed_mm_min);
        m.s_max = self.s_max.unwrap_or(m.s_max);
        m.laser_watts = self.laser_watts.unwrap_or(m.laser_watts);
        m.laser_mode = self.laser_mode.unwrap_or(m.laser_mode);
        m.laser_class = self.laser_class.or(m.laser_class);
    }

    pub fn validate(&self) -> Result<(), String> {
        let range = |name: &str, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!("{name} is {v}: it must be from {lo} to {hi}"))
            }
        };
        if self.name.is_empty() || self.name.chars().count() > MAX_PROFILE_NAME_CHARS {
            return Err(format!(
                "the name of a profile must be from 1 to {MAX_PROFILE_NAME_CHARS} characters"
            ));
        }
        match (self.travel_x_mm, self.travel_y_mm) {
            (None, None) => {}
            (Some(x), Some(y)) => {
                range("travel_x_mm", x, 1.0, 100_000.0)?;
                range("travel_y_mm", y, 1.0, 100_000.0)?;
            }
            _ => return Err("the travel needs both travel_x_mm and travel_y_mm".to_string()),
        }
        if let Some(p) = self.max_power_percent {
            crate::safety::validate_max(p)?;
        }
        if let Some(v) = self.max_speed_mm_min {
            crate::safety::validate_max_speed(v)?;
        }
        if let Some(s) = self.s_max {
            if s == 0 || s > 100_000 {
                return Err(format!("s_max is {s}: it must be from 1 to 100000"));
            }
        }
        if let Some(w) = self.laser_watts {
            range("laser_watts", w, 0.0, 1_000.0)?;
        }
        Ok(())
    }
}

/// The frame of the work (`phoenix-laser frame`): the rectangle that the head traces to show where the work will be. The laser stays off unless `pilot_percent` is more than 0 and the
/// command is also told `--confirm-laser-on`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameSettings {
    pub feed_mm_min: f64,
    /// How many times the rectangle is traced.
    pub laps: u32,
    /// How far outside of the work the rectangle goes.
    pub margin_mm: f64,
    /// A small power to make the frame visible; 0 keeps the laser off.
    pub pilot_percent: f64,
    /// The most that `pilot_percent` may be (a percent of full power); the limit of power of the machine still holds over it.
    pub max_pilot_percent: f64,
}

impl Default for FrameSettings {
    fn default() -> Self {
        FrameSettings {
            feed_mm_min: 3000.0,
            laps: 1,
            margin_mm: 0.0,
            pilot_percent: 0.0,
            max_pilot_percent: crate::safety::DEFAULT_MAX_PILOT_PERCENT,
        }
    }
}

impl FrameSettings {
    pub fn validate(&self, max_power_percent: f64) -> Result<(), String> {
        let range = |name: &str, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!("{name} is {v}: it must be from {lo} to {hi}"))
            }
        };
        range("frame feed_mm_min", self.feed_mm_min, 1.0, 30_000.0)?;
        range("frame margin_mm", self.margin_mm, 0.0, 100.0)?;
        crate::safety::validate_max_pilot(self.max_pilot_percent)?;
        range(
            "frame pilot_percent",
            self.pilot_percent,
            0.0,
            self.max_pilot_percent,
        )?;
        if self.laps == 0 || self.laps > 20 {
            return Err(format!(
                "frame laps is {}: it must be from 1 to 20",
                self.laps
            ));
        }
        if self.pilot_percent > 0.0 {
            crate::safety::check_power(
                "frame pilot_percent",
                self.pilot_percent,
                max_power_percent,
            )?;
        }
        Ok(())
    }
}

/// The focus test (`phoenix-laser focus`): a ladder of short lines burnt at different heights (Z) to find where the beam is sharpest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FocusSettings {
    /// The height of the first line.
    pub z_start_mm: f64,
    /// How much the height changes from a line to the next. It is 0 until the person says it, and then the test is refused: which way is down depends on the machine.
    pub z_step_mm: f64,
    pub steps: u32,
    pub length_mm: f64,
    /// The distance between two lines.
    pub spacing_mm: f64,
    pub feed_mm_min: f64,
    pub power_percent: f64,
}

impl Default for FocusSettings {
    fn default() -> Self {
        FocusSettings {
            z_start_mm: 0.0,
            z_step_mm: 0.0,
            steps: 9,
            length_mm: 10.0,
            spacing_mm: 2.0,
            feed_mm_min: 1000.0,
            power_percent: 30.0,
        }
    }
}

impl FocusSettings {
    /// The ranges. The limit of power is checked when the test is made, not here: a file with a low limit and no `[focus]` is still a good file.
    pub fn validate(&self) -> Result<(), String> {
        let range = |name: &str, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!("{name} is {v}: it must be from {lo} to {hi}"))
            }
        };
        range("focus z_start_mm", self.z_start_mm, -100.0, 100.0)?;
        range("focus z_step_mm", self.z_step_mm, -20.0, 20.0)?;
        range("focus length_mm", self.length_mm, 1.0, 100.0)?;
        range("focus spacing_mm", self.spacing_mm, 0.5, 20.0)?;
        range("focus feed_mm_min", self.feed_mm_min, 1.0, 30_000.0)?;
        range("focus power_percent", self.power_percent, 0.001, 100.0)?;
        if self.steps < 2 || self.steps > 30 {
            return Err(format!(
                "focus steps is {}: it must be from 2 to 30",
                self.steps
            ));
        }
        if self.z_step_mm.abs() * f64::from(self.steps - 1) > 50.0 {
            return Err("the focus would move more than 50 mm over the test".to_string());
        }
        Ok(())
    }
}

/// The test grid that is made from a material (`phoenix-laser calibrate --material`) and the figures burnt next to its squares.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalibrateSettings {
    /// How many powers and how many feeds the ladder around the material has.
    pub steps: u32,
    /// How far the ladder goes below and above what the material says, as a percent of it.
    pub spread_percent: f64,
    /// The power of each column and the feed of each row are burnt next to the squares of a grid made from a material (`--no-labels` takes them away; `--labels` also asks for them without a material).
    pub labels: bool,
    /// The height of the figures (mm).
    pub label_mm: f64,
    /// The lowest power of the ladder (a percent of full power): the ladder is held at it and never goes under.
    pub min_power_percent: f64,
    /// The lowest feed of the ladder (mm/min).
    pub min_feed_mm_min: f64,
}

impl Default for CalibrateSettings {
    fn default() -> Self {
        CalibrateSettings {
            steps: 5,
            spread_percent: 40.0,
            labels: true,
            label_mm: 3.0,
            min_power_percent: 1.0,
            min_feed_mm_min: 10.0,
        }
    }
}

impl CalibrateSettings {
    pub fn validate(&self) -> Result<(), String> {
        let max = crate::calibrate::MAX_CELLS;
        if self.steps < 1 || self.steps as usize > max {
            return Err(format!(
                "calibrate steps is {}: it must be from 1 to {max}",
                self.steps
            ));
        }
        if !(self.spread_percent.is_finite() && (0.0..=90.0).contains(&self.spread_percent)) {
            return Err(format!(
                "calibrate spread_percent is {}: it must be from 0 to 90",
                self.spread_percent
            ));
        }
        let top = crate::calibrate::MAX_LABEL_MM;
        if !(self.label_mm.is_finite() && (1.0..=top).contains(&self.label_mm)) {
            return Err(format!(
                "calibrate label_mm is {}: it must be from 1 to {top}",
                self.label_mm
            ));
        }
        if !(self.min_power_percent.is_finite()
            && self.min_power_percent > 0.0
            && self.min_power_percent <= 100.0)
        {
            return Err(format!(
                "calibrate min_power_percent is {}: it must be more than 0 up to 100",
                self.min_power_percent
            ));
        }
        if !(self.min_feed_mm_min.is_finite()
            && self.min_feed_mm_min > 0.0
            && self.min_feed_mm_min <= 30000.0)
        {
            return Err(format!(
                "calibrate min_feed_mm_min is {}: it must be more than 0 up to 30000",
                self.min_feed_mm_min
            ));
        }
        Ok(())
    }
}

/// How much of a QR symbol can be damaged and still be read: the more, the larger the symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QrEcc {
    /// About 7 % of the symbol.
    L,
    /// About 15 %.
    M,
    /// About 25 %.
    Q,
    /// About 30 %.
    H,
}

impl QrEcc {
    /// The level a word names (`l`, `m`, `q` or `h`, in any case).
    pub fn from_word(word: &str) -> Option<QrEcc> {
        match word.trim().to_ascii_lowercase().as_str() {
            "l" => Some(QrEcc::L),
            "m" => Some(QrEcc::M),
            "q" => Some(QrEcc::Q),
            "h" => Some(QrEcc::H),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            QrEcc::L => "L",
            QrEcc::M => "M",
            QrEcc::Q => "Q",
            QrEcc::H => "H",
        }
    }
}

/// A QR symbol burnt by filling its dark modules (`phoenix-laser qr`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QrSettings {
    /// The side of a module (mm).
    pub module_mm: f64,
    /// The distance between the lines that fill a module (mm); not more than a module.
    pub line_mm: f64,
    /// A percent of full power; the limit of power of the machine still holds over it.
    pub power_percent: f64,
    pub speed_mm_min: f64,
    /// How many times the whole symbol is burnt.
    pub passes: u32,
    /// The most bytes that the data may have.
    pub max_bytes: u32,
    /// The largest version of the symbol (1 to 4); data that does not fit is refused, never cut.
    pub max_version: u32,
    pub ecc: QrEcc,
    /// The largest side of the symbol (mm); a bigger one is refused, never shrunk.
    pub max_size_mm: f64,
    /// The most burning moves of the program, all passes together.
    pub max_lines: u32,
    /// Burn the light modules instead of the dark ones, so that the symbol is left bare in a burnt plate (off by default).
    pub invert: bool,
    /// The run-up at each end of a burnt line (mm), burnt with the laser off so that the head is at speed when the laser comes on (0 is none, the default).
    pub overscan_mm: f64,
    /// The symbol is turned into its mirror image, to be burnt on the back of glass or acrylic and read from the front (off by default).
    pub mirror: bool,
    /// The longest time that the burning itself may take (minutes): a symbol that would take longer is refused, never cut down.
    pub max_minutes: f64,
    /// The width of a burnt border around an inverted symbol, in modules (0 is none, the default; at most 8): the symbol is left bare in a burnt plate. It needs `invert`.
    pub border_modules: u32,
}

impl Default for QrSettings {
    fn default() -> Self {
        QrSettings {
            module_mm: 1.0,
            line_mm: 0.1,
            power_percent: 20.0,
            speed_mm_min: 1000.0,
            passes: 1,
            max_bytes: 40,
            max_version: 4,
            ecc: QrEcc::M,
            max_size_mm: 100.0,
            max_lines: 100_000,
            invert: false,
            overscan_mm: 0.0,
            mirror: false,
            max_minutes: 240.0,
            border_modules: 0,
        }
    }
}

impl QrSettings {
    pub fn validate(&self) -> Result<(), String> {
        let range = |name: &str, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!("qr {name} is {v}: it must be from {lo} to {hi}"))
            }
        };
        range("module_mm", self.module_mm, 0.2, 10.0)?;
        range("line_mm", self.line_mm, 0.02, self.module_mm)?;
        if !(self.power_percent.is_finite()
            && self.power_percent > 0.0
            && self.power_percent <= 100.0)
        {
            return Err(format!(
                "qr power_percent is {}: it must be more than 0 up to 100",
                self.power_percent
            ));
        }
        range("speed_mm_min", self.speed_mm_min, 1.0, 30_000.0)?;
        range("max_size_mm", self.max_size_mm, 1.0, 1000.0)?;
        range("overscan_mm", self.overscan_mm, 0.0, 20.0)?;
        range("max_minutes", self.max_minutes, 1.0, 1440.0)?;
        if self.border_modules > 8 {
            return Err(format!(
                "qr border_modules is {}: it must be from 0 to 8",
                self.border_modules
            ));
        }
        for (name, v, hi) in [
            ("passes", self.passes, 20),
            ("max_bytes", self.max_bytes, 78),
            ("max_version", self.max_version, 4),
            ("max_lines", self.max_lines, 1_000_000),
        ] {
            if v == 0 || v > hi {
                return Err(format!("qr {name} is {v}: it must be from 1 to {hi}"));
            }
        }
        Ok(())
    }
}

/// A Code 128 barcode burnt by filling its bars with lines (`phoenix-laser barcode`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarcodeSettings {
    /// The width of the narrowest bar (mm).
    pub module_mm: f64,
    /// The height of the bars (mm).
    pub height_mm: f64,
    /// The distance between the lines that fill a bar (mm); not more than a module.
    pub line_mm: f64,
    /// A percent of full power; the limit of power of the machine still holds over it.
    pub power_percent: f64,
    pub speed_mm_min: f64,
    /// How many times the whole barcode is burnt.
    pub passes: u32,
    /// The most characters that the data may have.
    pub max_chars: u32,
    /// The widest barcode (mm); a wider one is refused, never shrunk.
    pub max_width_mm: f64,
    /// The most burning moves of the program, all passes together.
    pub max_lines: u32,
    /// The longest time that the burning itself may take (minutes): a barcode that would take longer is refused, never cut down.
    pub max_minutes: f64,
    /// The barcode is turned into its mirror image, to be burnt on the back of glass or acrylic and read from the front (off by default).
    pub mirror: bool,
}

impl Default for BarcodeSettings {
    fn default() -> Self {
        BarcodeSettings {
            module_mm: 0.4,
            height_mm: 10.0,
            line_mm: 0.1,
            power_percent: 20.0,
            speed_mm_min: 1000.0,
            passes: 1,
            max_chars: 20,
            max_width_mm: 150.0,
            max_lines: 100_000,
            max_minutes: 240.0,
            mirror: false,
        }
    }
}

impl BarcodeSettings {
    pub fn validate(&self) -> Result<(), String> {
        let range = |name: &str, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!(
                    "barcode {name} is {v}: it must be from {lo} to {hi}"
                ))
            }
        };
        range("module_mm", self.module_mm, 0.1, 5.0)?;
        range("height_mm", self.height_mm, 1.0, 100.0)?;
        range("line_mm", self.line_mm, 0.02, self.module_mm)?;
        if !(self.power_percent.is_finite()
            && self.power_percent > 0.0
            && self.power_percent <= 100.0)
        {
            return Err(format!(
                "barcode power_percent is {}: it must be more than 0 up to 100",
                self.power_percent
            ));
        }
        range("speed_mm_min", self.speed_mm_min, 1.0, 30_000.0)?;
        range("max_width_mm", self.max_width_mm, 1.0, 1000.0)?;
        range("max_minutes", self.max_minutes, 1.0, 1440.0)?;
        for (name, v, hi) in [
            ("passes", self.passes, 20),
            ("max_chars", self.max_chars, 80),
            ("max_lines", self.max_lines, 1_000_000),
        ] {
            if v == 0 || v > hi {
                return Err(format!("barcode {name} is {v}: it must be from 1 to {hi}"));
            }
        }
        Ok(())
    }
}

/// The positioning marks (`phoenix-laser marks`): an L at each corner of the rectangle of the work, and a cross in the middle when it is asked for, burnt at a low power.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarksSettings {
    /// The length of each arm of an L (mm); not more than half a side of the rectangle that the marks go round.
    pub arm_mm: f64,
    /// How far outside of the rectangle of the work the marks are burnt (mm), so that they stay outside of what is burnt later.
    pub margin_mm: f64,
    /// A percent of full power; the limit of power of the machine still holds over it.
    pub power_percent: f64,
    pub speed_mm_min: f64,
    /// How many times the marks are burnt.
    pub passes: u32,
    /// A cross in the middle of the rectangle too, with arms half as long as an arm of an L (off by default).
    pub centre_cross: bool,
}

impl Default for MarksSettings {
    fn default() -> Self {
        MarksSettings {
            arm_mm: 5.0,
            margin_mm: 0.0,
            power_percent: 10.0,
            speed_mm_min: 1000.0,
            passes: 1,
            centre_cross: false,
        }
    }
}

impl MarksSettings {
    pub fn validate(&self) -> Result<(), String> {
        let range = |name: &str, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!("marks {name} is {v}: it must be from {lo} to {hi}"))
            }
        };
        range("arm_mm", self.arm_mm, 1.0, 100.0)?;
        range("margin_mm", self.margin_mm, 0.0, 50.0)?;
        if !(self.power_percent.is_finite()
            && self.power_percent > 0.0
            && self.power_percent <= 100.0)
        {
            return Err(format!(
                "marks power_percent is {}: it must be more than 0 up to 100",
                self.power_percent
            ));
        }
        range("speed_mm_min", self.speed_mm_min, 1.0, 30_000.0)?;
        if self.passes == 0 || self.passes > 20 {
            return Err(format!(
                "marks passes is {}: it must be from 1 to 20",
                self.passes
            ));
        }
        Ok(())
    }
}

/// The EH3D server this program can send programs to (`[server]`): its address, the token of this program, the id of its laser machine and the limits of the link, with the keys and ranges every
/// program of the suite reads. Nothing is sent while the address is empty. The token is kept as text in the settings file (or in the variable `PHOENIX_LASER_SERVER_TOKEN`) and never shows in a
/// `Debug` or in a message.
#[derive(Clone, PartialEq, Eq)]
pub struct ServerSettings {
    /// `host:port` of the server; empty means no server.
    pub server_address: String,
    pub server_token: String,
    /// The id of the laser machine on the server: letters, digits, `_` and `-`, up to 64.
    pub server_machine: String,
    /// The seconds one try may take (1 to 120).
    pub server_timeout_s: u64,
    /// The tries more after a failure on the network (0 to 5); a request that makes something is never sent twice.
    pub server_retries: u32,
    /// Look for the server on the local network. Off by default: the program asks nothing of the network unless the person turns it on, and it has no resolver of its own yet.
    pub server_mdns: bool,
    /// The key of this station on the server (`eh3dst_...`, write-only: the login sends it, so the server counts it as made at the workshop); empty: none.
    pub server_station_key: String,
    /// Plain HTTP also to an address outside the local network (off: only this computer and private addresses).
    pub server_plain_any_host: bool,
    /// With an `https://` address: the SHA-256 fingerprints of the certificate of the server (comma-separated), and whether only those are taken (on).
    pub server_tls_pin: String,
    pub server_tls_pinning: bool,
    /// The token is kept in the keychain of the system and not in the settings file: the switch `server_token_keychain` of the client of the suite
    /// (on by default). See [`crate::server::resolve_token`].
    pub server_token_keychain: bool,
}

impl Default for ServerSettings {
    fn default() -> Self {
        ServerSettings {
            server_address: String::new(),
            server_token: String::new(),
            server_machine: String::new(),
            server_timeout_s: 15,
            server_retries: 2,
            server_mdns: false,
            server_station_key: String::new(),
            server_plain_any_host: false,
            server_tls_pin: String::new(),
            server_tls_pinning: true,
            server_token_keychain: true,
        }
    }
}

impl std::fmt::Debug for ServerSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerSettings")
            .field("server_address", &self.server_address)
            .field(
                "server_token",
                &if self.server_token.is_empty() {
                    ""
                } else {
                    "***"
                },
            )
            .field("server_machine", &self.server_machine)
            .field("server_timeout_s", &self.server_timeout_s)
            .field("server_retries", &self.server_retries)
            .field("server_mdns", &self.server_mdns)
            .field(
                "server_station_key",
                &if self.server_station_key.is_empty() {
                    ""
                } else {
                    "***"
                },
            )
            .field("server_plain_any_host", &self.server_plain_any_host)
            .field("server_tls_pin", &self.server_tls_pin)
            .field("server_tls_pinning", &self.server_tls_pinning)
            .field("server_token_keychain", &self.server_token_keychain)
            .finish()
    }
}

impl ServerSettings {
    /// Is there a server to talk to?
    pub fn is_configured(&self) -> bool {
        !self.server_address.trim().is_empty()
    }

    pub fn validate(&self) -> Result<(), String> {
        let bad = |c: char| c.is_whitespace() || c.is_control();
        if self.server_address.chars().any(bad) {
            return Err("server_address must not hold a space or a control character".to_string());
        }
        if self.server_token.chars().any(bad) {
            return Err("server_token must not hold a space or a control character".to_string());
        }
        let m = &self.server_machine;
        if !m.is_empty()
            && !((1..=64).contains(&m.len())
                && m.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
        {
            return Err(format!(
                "server_machine is '{m}': it must be letters, digits, _ and -, up to 64"
            ));
        }
        if !(1..=120).contains(&self.server_timeout_s) {
            return Err(format!(
                "server_timeout_s is {}: it must be from 1 to 120",
                self.server_timeout_s
            ));
        }
        if self.server_retries > 5 {
            return Err(format!(
                "server_retries is {}: it must be from 0 to 5",
                self.server_retries
            ));
        }
        Ok(())
    }
}

/// What is held back before a program, a vector job or a test fire is sent to the server (`phoenix-laser server`, and the send button of the window).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SendSettings {
    /// The most power (a percent of full power) that is sent, whatever the machine allows: the laser machine of the server is a simulator whose default limit is 40 %, and a job over it would only
    /// be refused there, so it is refused here first and says why. The limit of power of the machine still holds under it.
    pub max_power_percent: f64,
}

impl Default for SendSettings {
    fn default() -> Self {
        SendSettings {
            max_power_percent: crate::safety::DEFAULT_SEND_POWER_PERCENT,
        }
    }
}

impl SendSettings {
    pub fn validate(&self) -> Result<(), String> {
        crate::safety::validate_max(self.max_power_percent).map_err(|e| format!("[send] {e}"))
    }
}

/// The test fire of the window (`[test_fire]`): the button that lights the laser at a low power, to find the focus or to place the work, only while it is held. Off unless the file of the
/// person says otherwise, and an `.eh3d` project cannot turn it on or raise any of its values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TestFireSettings {
    /// The window shows the button.
    pub button: bool,
    /// The power, in percent of full power (0.001 to 10). The limits of the machine, of `[send]` and of the server still hold over it.
    pub power_percent: f64,
    /// The length of each pulse (s, 0.01 to 1). The button is held by sending one pulse after another, so this is the longest the beam stays on once the button is let go or the link is lost.
    pub pulse_s: f64,
    /// The longest one press lasts (s, 0.5 to 10), whatever the button says.
    pub max_hold_s: f64,
}

impl Default for TestFireSettings {
    fn default() -> Self {
        TestFireSettings {
            button: false,
            power_percent: 1.0,
            pulse_s: 0.2,
            max_hold_s: 5.0,
        }
    }
}

impl TestFireSettings {
    pub fn validate(&self) -> Result<(), String> {
        for (name, v, lo, hi) in [
            ("power_percent", self.power_percent, 0.001, 10.0),
            ("pulse_s", self.pulse_s, 0.01, 1.0),
            ("max_hold_s", self.max_hold_s, 0.5, 10.0),
        ] {
            if !(v.is_finite() && (lo..=hi).contains(&v)) {
                return Err(format!(
                    "[test_fire] {name} is {v}: it must be from {lo} to {hi}"
                ));
            }
        }
        Ok(())
    }
}

/// The speeds a serial port of a controller can be opened at.
pub const SERIAL_BAUDS: [u32; 9] = [
    9600, 19200, 38400, 57600, 115200, 230400, 250000, 460800, 921600,
];
/// The longest the program waits for a controller to come back after its serial port is opened (ms).
pub const MAX_SERIAL_SETTLE_MS: u64 = 10_000;

/// The way to a controller (`[grbl]`). A serial port is off unless the file of the person says otherwise, and an `.eh3d` project cannot turn it on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrblSettings {
    /// The command `grbl` may open a serial port (in a build that has the feature `serial`).
    pub serial: bool,
    /// The speed of the port.
    pub serial_baud: u32,
    /// How long (ms) the program waits after opening the port: many boards restart.
    pub serial_settle_ms: u64,
}

impl Default for GrblSettings {
    fn default() -> Self {
        GrblSettings {
            serial: false,
            serial_baud: 115_200,
            serial_settle_ms: 2000,
        }
    }
}

impl GrblSettings {
    pub fn validate(&self) -> Result<(), String> {
        if !SERIAL_BAUDS.contains(&self.serial_baud) {
            return Err(format!(
                "grbl serial_baud is {}: it is one of {SERIAL_BAUDS:?}",
                self.serial_baud
            ));
        }
        if self.serial_settle_ms > MAX_SERIAL_SETTLE_MS {
            return Err(format!(
                "grbl serial_settle_ms is {}: it must be from 0 to {MAX_SERIAL_SETTLE_MS}",
                self.serial_settle_ms
            ));
        }
        Ok(())
    }
}

/// The journal that is noted on its own when a program is written or sent (`[journal]`). Off unless the file says otherwise.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JournalSettings {
    /// A line is added to `file` after a program is written or sent.
    pub auto: bool,
    /// The journal (empty: none).
    pub file: String,
}

impl JournalSettings {
    pub fn validate(&self) -> Result<(), String> {
        if self.auto && self.file.is_empty() {
            return Err("[journal] auto is on and file names no journal".to_string());
        }
        if self.file.chars().any(char::is_control) {
            return Err("[journal] file must not hold a control character".to_string());
        }
        Ok(())
    }
}

/// How a picture is burnt line by line (`[raster]`). Everything is off unless the file says otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RasterSettings {
    /// The power of each dot follows its grey level, with no dithering.
    pub grayscale: bool,
    /// The power of the lightest grey that is burnt in grayscale, a percent of full power.
    pub min_power_percent: f64,
    /// Every line from left to right.
    pub one_way: bool,
    /// Lines from right to left are written this far to the right (mm).
    pub scan_offset_mm: f64,
    /// Every run of burnt dots is this much shorter (mm).
    pub dot_correction_mm: f64,
}

impl RasterSettings {
    pub fn validate(&self) -> Result<(), String> {
        let range = |key: &str, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && v >= lo && v <= hi {
                Ok(())
            } else {
                Err(format!(
                    "[raster] {key} is {v}: it must be from {lo} to {hi}"
                ))
            }
        };
        range("min_power_percent", self.min_power_percent, 0.0, 100.0)?;
        let o = crate::raster::MAX_SCAN_OFFSET_MM;
        range("scan_offset_mm", self.scan_offset_mm, -o, o)?;
        range("dot_correction_mm", self.dot_correction_mm, 0.0, 2.5)
    }

    pub fn sweep(&self) -> crate::raster::Sweep {
        crate::raster::Sweep {
            one_way: self.one_way,
            scan_offset_mm: self.scan_offset_mm,
            dot_correction_mm: self.dot_correction_mm,
        }
    }
}

/// Where the rows of a text of several lines start (`phoenix-laser text --align`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    /// Every row starts at the left edge of the text (the default).
    Left,
    /// Every row is centred on the box of the text.
    Centre,
    /// Every row ends at the right edge of the text.
    Right,
}

impl TextAlign {
    /// The alignment a word names (`left`, `center`, `centre` or `right`, in any case).
    pub fn from_word(word: &str) -> Option<TextAlign> {
        match word.trim().to_ascii_lowercase().as_str() {
            "left" => Some(TextAlign::Left),
            "center" | "centre" => Some(TextAlign::Centre),
            "right" => Some(TextAlign::Right),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            TextAlign::Left => "left",
            TextAlign::Centre => "center",
            TextAlign::Right => "right",
        }
    }
}

/// A line of text burnt with the font of strokes of the program (`phoenix-laser text`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextSettings {
    /// The height of a capital letter (mm).
    pub height_mm: f64,
    /// The tallest letter that is accepted (mm): a bigger one is refused, never cut down.
    pub max_height_mm: f64,
    /// The gap between two letters, as a percent of the height.
    pub spacing_percent: f64,
    /// The gap between two lines, as a percent of the height.
    pub line_spacing_percent: f64,
    /// A percent of full power; the limit of power of the machine still holds over it.
    pub power_percent: f64,
    pub speed_mm_min: f64,
    /// How many times the whole text is burnt.
    pub passes: u32,
    /// The most characters that a text may have.
    pub max_chars: u32,
    /// The text is turned into its mirror image, to be burnt on the back of glass or acrylic and read from the front (off by default).
    pub mirror: bool,
    /// Where the rows of a text of several lines start: at the left (the default), centred or at the right.
    pub align: TextAlign,
    /// The longest time that the burning itself may take (minutes): a text that would take longer is refused, never cut down.
    pub max_minutes: f64,
}

impl Default for TextSettings {
    fn default() -> Self {
        TextSettings {
            height_mm: 10.0,
            max_height_mm: 100.0,
            spacing_percent: 25.0,
            line_spacing_percent: 50.0,
            power_percent: 20.0,
            speed_mm_min: 1000.0,
            passes: 1,
            max_chars: 200,
            mirror: false,
            align: TextAlign::Left,
            max_minutes: 240.0,
        }
    }
}

impl TextSettings {
    pub fn validate(&self) -> Result<(), String> {
        let range = |name: &str, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!("text {name} is {v}: it must be from {lo} to {hi}"))
            }
        };
        range("max_height_mm", self.max_height_mm, 1.0, 1000.0)?;
        range("height_mm", self.height_mm, 1.0, self.max_height_mm)?;
        range("max_minutes", self.max_minutes, 1.0, 1440.0)?;
        range("spacing_percent", self.spacing_percent, 0.0, 200.0)?;
        range(
            "line_spacing_percent",
            self.line_spacing_percent,
            0.0,
            300.0,
        )?;
        if !(self.power_percent.is_finite()
            && self.power_percent > 0.0
            && self.power_percent <= 100.0)
        {
            return Err(format!(
                "text power_percent is {}: it must be more than 0 up to 100",
                self.power_percent
            ));
        }
        range("speed_mm_min", self.speed_mm_min, 1.0, 30_000.0)?;
        if self.passes == 0 || self.passes > 20 {
            return Err(format!(
                "text passes is {}: it must be from 1 to 20",
                self.passes
            ));
        }
        if self.max_chars == 0 || self.max_chars > 5_000 {
            return Err(format!(
                "text max_chars is {}: it must be from 1 to 5000",
                self.max_chars
            ));
        }
        Ok(())
    }
}

/// The folders that the files of the command line are kept to (`[paths]`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PathsSettings {
    /// The folders a file may be read from or written to by a command; none (the default) holds no file to any folder.
    pub allowed: Vec<String>,
}

/// The most folders `[paths]` lists, and the longest name of one.
pub const MAX_ALLOWED_FOLDERS: usize = 32;
pub const MAX_FOLDER_CHARS: usize = 260;

impl PathsSettings {
    pub fn validate(&self) -> Result<(), String> {
        if self.allowed.len() > MAX_ALLOWED_FOLDERS {
            return Err(format!(
                "paths allowed lists {} folders: at most {MAX_ALLOWED_FOLDERS}",
                self.allowed.len()
            ));
        }
        for folder in &self.allowed {
            if folder.trim().is_empty() || folder.chars().count() > MAX_FOLDER_CHARS {
                return Err(format!(
                    "paths allowed holds a folder that is empty or longer than {MAX_FOLDER_CHARS} characters"
                ));
            }
        }
        Ok(())
    }
}

/// The check of a program (`phoenix-laser verify`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VerifySettings {
    /// How far (mm) the head may go past the bed with the laser off, as the overscan of another program does: 0 allows none. Burning outside the bed always fails.
    pub overscan_mm: f64,
    /// How far (mm) the straight pieces that an arc (G2 or G3) of a program is cut into may lie from the true arc.
    pub arc_tolerance_mm: f64,
    /// A full power of the controller (`$30`) that is not `s_max` is only a warning. Off by default: a wrongly scaled power can burn more than asked.
    pub s_max_mismatch_warns: bool,
}

impl Default for VerifySettings {
    fn default() -> Self {
        VerifySettings {
            overscan_mm: 0.0,
            arc_tolerance_mm: crate::preview::DEFAULT_ARC_TOLERANCE_MM,
            s_max_mismatch_warns: false,
        }
    }
}

impl VerifySettings {
    pub fn validate(&self) -> Result<(), String> {
        let max = crate::verify::MAX_OVERSCAN_MM;
        if !(self.overscan_mm.is_finite() && (0.0..=max).contains(&self.overscan_mm)) {
            return Err(format!(
                "verify overscan_mm is {}: it must be from 0 to {max}",
                self.overscan_mm
            ));
        }
        let (lo, hi) = crate::preview::ARC_TOLERANCE_RANGE_MM;
        if self.arc_tolerance_mm.is_finite() && (lo..=hi).contains(&self.arc_tolerance_mm) {
            Ok(())
        } else {
            Err(format!(
                "verify arc_tolerance_mm is {}: it must be from {lo} to {hi}",
                self.arc_tolerance_mm
            ))
        }
    }
}

/// How a picture is followed for its contours (`phoenix-laser trace`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TraceSettings {
    /// From 0 to 255: a grey level under it is ink (over it with `invert`).
    pub threshold: u8,
    /// The light parts are ink and the dark parts are paper.
    pub invert: bool,
    /// A point is dropped when the line stays within this distance (mm) without it; 0 keeps them all.
    pub simplify_mm: f64,
    /// A contour that encloses less than this (mm2) is a speck and is left out.
    pub min_area_mm2: f64,
    /// A picture with more pixels than this is reduced before it is followed.
    pub max_pixels: usize,
    /// A picture with more contours than this is an error.
    pub max_contours: usize,
    /// A picture with more pieces of border than this is an error.
    pub max_segments: usize,
}

impl Default for TraceSettings {
    fn default() -> Self {
        TraceSettings {
            threshold: 128,
            invert: false,
            simplify_mm: 0.02,
            min_area_mm2: 0.05,
            max_pixels: 4_000_000,
            max_contours: 20_000,
            max_segments: 2_000_000,
        }
    }
}

impl TraceSettings {
    pub fn validate(&self) -> Result<(), String> {
        let range = |name: &str, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!("trace {name} is {v}: it must be from {lo} to {hi}"))
            }
        };
        range("simplify_mm", self.simplify_mm, 0.0, 5.0)?;
        range("min_area_mm2", self.min_area_mm2, 0.0, 1_000_000.0)?;
        for (name, v, hi) in [
            ("max_pixels", self.max_pixels, 25_000_000),
            ("max_contours", self.max_contours, 1_000_000),
            ("max_segments", self.max_segments, 50_000_000),
        ] {
            if v == 0 || v > hi {
                return Err(format!("trace {name} is {v}: it must be from 1 to {hi}"));
            }
        }
        Ok(())
    }
}

/// Where the lower left corner of the drawing goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    /// The lower left corner of the shapes is the origin (like a picture).
    Bbox,
    /// The page of the file is kept: its lower left corner is the origin when the file says its size.
    Page,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub read: ReadOptions,
    pub group_by: GroupBy,
    pub align: Align,
    /// The ends of two open paths closer than this (mm) are joined.
    pub join_tolerance_mm: f64,
    pub join_max_paths: usize,
    pub order_max_items: usize,
    pub containment_max_items: usize,
    pub two_opt: bool,
    /// The most moves the improvement of the order tries.
    pub two_opt_budget: u64,
    /// The 2-opt improvement is not tried for more contours than this.
    pub two_opt_max_items: usize,
    /// A contour with more points than this is not offset.
    pub offset_max_points: usize,
    pub max_hatch_lines: usize,
    /// A piece of a cut that was already cut in the same operation is not cut again.
    pub merge_doubled: bool,
    pub machine: Machine,
    /// The machines and lasers that the file describes (`[profile NAME]`).
    pub profiles: Vec<Profile>,
    /// The profile that is applied to `machine` (its name, in lower case), if one was chosen.
    pub profile: Option<String>,
    /// The machine as `[machine]` wrote it, before any profile: a profile chosen later is applied over this, never over another profile.
    pub base_machine: Machine,
    pub frame: FrameSettings,
    pub focus: FocusSettings,
    pub trace: TraceSettings,
    pub verify: VerifySettings,
    /// The folders the files of a command are kept to (`[paths]`).
    pub paths: PathsSettings,
    pub calibrate: CalibrateSettings,
    pub text: TextSettings,
    /// The QR symbol (`phoenix-laser qr`).
    pub qr: QrSettings,
    /// The Code 128 barcode (`phoenix-laser barcode`).
    pub barcode: BarcodeSettings,
    /// The positioning marks (`phoenix-laser marks`).
    pub marks: MarksSettings,
    /// The calibration board of a camera over the bed (`[camera]`), read only by the command `camera`.
    pub camera: crate::camera::Board,
    /// The EH3D server the programs can be sent to (`phoenix-laser server`).
    pub server: ServerSettings,
    /// What is held back before something is sent to the server (`[send]`).
    pub send: SendSettings,
    /// The test fire of the window (`[test_fire]`).
    pub test_fire: TestFireSettings,
    /// The journal noted on its own after a program is written or sent (`[journal]`).
    pub journal: JournalSettings,
    /// The file of the macros of the person (`[macros] file`; empty: none).
    pub macros_file: String,
    /// The book of presets where the window keeps the links of the layers (`[presets] book`): [`DEFAULT_BOOK`], the default, is a file in the settings folder of the user, a path is
    /// that file, and empty (`none`) keeps no book.
    pub presets_book: String,
    /// The way to a controller through its port (`[grbl]`).
    pub grbl: GrblSettings,
    /// The rectangles of the bed a program must keep out of (`[zone NAME]`).
    pub zones: Vec<Zone>,
    /// The emergency stop, the enclosure and the air assist as the file says them (`[interlocks]`).
    pub interlocks: Interlocks,
    /// The extra passes over the layers (`[sublayer LAYER/LABEL]`): each starts from the settings of its layer.
    pub sublayers: Vec<SubLayer>,
    /// What a job changes for single objects of the drawing (a file of objects or `--object`), never read from the settings file.
    pub objects: crate::objects::ObjectSettings,
    /// The changes of the drawing that the command line asks for; no file sets them.
    pub reshape: crate::reshape::Reshape,
    /// Where the work starts and the acceleration its time is worked out with (`[job]`).
    pub job: JobSettings,
    /// The range of the live adjustment of the power and of the speed (`[live]`).
    pub live: LiveSettings,
    /// The tone curve of a picture before it becomes dots (`phoenix-laser engrave` and the window).
    pub tone: Tone,
    /// How a picture is burnt line by line (`[raster]`).
    pub raster: RasterSettings,
    pub defaults: LayerParams,
    /// The settings of the layers that the file names, by name (lower case).
    pub layers: Vec<(String, LayerParams)>,
    /// The limits of the panel «Attachments» (`attachments.max_mb`, `viewer.max_*_mb`).
    pub panel: eh3d_attachpanel::PanelLimits,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            read: ReadOptions::default(),
            group_by: GroupBy::Auto,
            align: Align::Bbox,
            join_tolerance_mm: 0.01,
            join_max_paths: 5_000,
            order_max_items: 20_000,
            containment_max_items: 1_500,
            two_opt: true,
            two_opt_budget: 20_000_000,
            two_opt_max_items: 2_000,
            offset_max_points: 5_000,
            max_hatch_lines: 100_000,
            merge_doubled: false,
            machine: Machine::default(),
            profiles: Vec::new(),
            profile: None,
            base_machine: Machine::default(),
            frame: FrameSettings::default(),
            focus: FocusSettings::default(),
            trace: TraceSettings::default(),
            verify: VerifySettings::default(),
            paths: PathsSettings::default(),
            calibrate: CalibrateSettings::default(),
            text: TextSettings::default(),
            qr: QrSettings::default(),
            barcode: BarcodeSettings::default(),
            marks: MarksSettings::default(),
            camera: crate::camera::Board::default(),
            server: ServerSettings::default(),
            send: SendSettings::default(),
            test_fire: TestFireSettings::default(),
            macros_file: String::new(),
            presets_book: DEFAULT_BOOK.to_string(),
            journal: JournalSettings::default(),
            grbl: GrblSettings::default(),
            zones: Vec::new(),
            interlocks: Interlocks::default(),
            sublayers: Vec::new(),
            objects: crate::objects::ObjectSettings::default(),
            reshape: crate::reshape::Reshape::default(),
            job: JobSettings::default(),
            live: LiveSettings::default(),
            tone: Tone::default(),
            raster: RasterSettings::default(),
            defaults: LayerParams::default(),
            layers: Vec::new(),
            panel: eh3d_attachpanel::PanelLimits::default(),
        }
    }
}

impl Settings {
    /// The settings of a layer: the ones the file names for it, or the defaults.
    pub fn params_for(&self, key: &str) -> LayerParams {
        let k = key.trim().to_lowercase();
        self.layers
            .iter()
            .find(|(name, _)| *name == k)
            .map_or(self.defaults, |(_, p)| *p)
    }

    /// Applies the profile `name` to the machine: its values win over `[machine]`. A name that the file does not have is an error that lists the ones it has.
    pub fn apply_profile(&mut self, name: &str) -> Result<(), String> {
        let key = name.trim().to_lowercase();
        let Some(p) = self.profiles.iter().find(|p| p.name == key).cloned() else {
            let have: Vec<&str> = self.profiles.iter().map(|p| p.name.as_str()).collect();
            return Err(format!(
                "there is no profile '{}' (the file has: {})",
                name.trim(),
                if have.is_empty() {
                    "none".to_string()
                } else {
                    have.join(", ")
                }
            ));
        };
        self.machine = self.base_machine;
        p.apply_to(&mut self.machine);
        self.profile = Some(key);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        self.read.validate()?;
        if self.profiles.len() > MAX_PROFILES {
            return Err(format!(
                "the settings describe more than {MAX_PROFILES} profiles"
            ));
        }
        for p in &self.profiles {
            p.validate()
                .map_err(|e| format!("profile {}: {e}", p.name))?;
        }
        let m = &self.machine;
        let range = |name: &str, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!("{name} is {v}: it must be from {lo} to {hi}"))
            }
        };
        if m.s_max == 0 || m.s_max > 100_000 {
            return Err(format!("s_max is {}: it must be from 1 to 100000", m.s_max));
        }
        if m.max_passes == 0 || m.max_passes > 1_000 {
            return Err(format!(
                "max_passes is {}: it must be from 1 to 1000",
                m.max_passes
            ));
        }
        crate::safety::validate_max(m.max_power_percent)?;
        crate::safety::validate_max_speed(m.max_speed_mm_min)?;
        range("overscan", m.overscan_mm, 0.0, 50.0)?;
        range("rapid", m.rapid_mm_min, 1.0, 100_000.0)?;
        range("laser_watts", m.laser_watts, 0.0, 1_000.0)?;
        self.camera.validate()?;
        range("origin x", m.origin.0, -100_000.0, 100_000.0)?;
        range("origin y", m.origin.1, -100_000.0, 100_000.0)?;
        range("focus_z", m.focus_z_mm, -1_000.0, 1_000.0)?;
        if let Some((bx, by)) = m.bed_mm {
            range("bed x", bx, 1.0, 100_000.0)?;
            range("bed y", by, 1.0, 100_000.0)?;
        }
        range("join_tolerance", self.join_tolerance_mm, 0.0, 1.0)?;
        for (name, v, hi) in [
            ("join_max_paths", self.join_max_paths, 1_000_000),
            ("order_max_items", self.order_max_items, 1_000_000),
            ("two_opt_max_items", self.two_opt_max_items, 100_000),
            ("containment_max_items", self.containment_max_items, 100_000),
            ("offset_max_points", self.offset_max_points, 1_000_000),
            ("max_hatch_lines", self.max_hatch_lines, 10_000_000),
        ] {
            if v == 0 || v > hi {
                return Err(format!("{name} is {v}: it must be from 1 to {hi}"));
            }
        }
        if self.two_opt_budget > 10_000_000_000 {
            return Err("two_opt_budget is too large".to_string());
        }
        self.frame.validate(m.max_power_percent)?;
        self.focus.validate()?;
        self.trace.validate()?;
        self.verify.validate()?;
        self.paths.validate()?;
        self.calibrate.validate()?;
        self.text.validate()?;
        self.qr.validate()?;
        self.barcode.validate()?;
        self.marks.validate()?;
        self.server.validate()?;
        self.send.validate()?;
        self.test_fire.validate()?;
        self.journal.validate()?;
        self.grbl.validate()?;
        self.job.validate()?;
        self.live.validate()?;
        if self.zones.len() > MAX_ZONES {
            return Err(format!("the settings describe more than {MAX_ZONES} zones"));
        }
        for z in &self.zones {
            z.validate()?;
        }
        self.raster.validate()?;
        self.tone.validate()?;
        self.defaults.validate(m.max_passes)?;
        if self.defaults.mode != LayerMode::Skip {
            crate::safety::check_power("power", self.defaults.power_percent, m.max_power_percent)
                .map_err(|e| format!("[defaults]: {e}"))?;
            crate::safety::check_speed("speed", self.defaults.speed_mm_min, m.max_speed_mm_min)
                .map_err(|e| format!("[defaults]: {e}"))?;
        }
        if self.layers.len() > MAX_LAYERS {
            return Err(format!(
                "the settings describe more than {MAX_LAYERS} layers"
            ));
        }
        for (name, p) in &self.layers {
            p.validate(m.max_passes)
                .map_err(|e| format!("layer {name}: {e}"))?;
            if p.mode != LayerMode::Skip {
                crate::safety::check_power("power", p.power_percent, m.max_power_percent)
                    .map_err(|e| format!("layer {name}: {e}"))?;
                crate::safety::check_speed("speed", p.speed_mm_min, m.max_speed_mm_min)
                    .map_err(|e| format!("layer {name}: {e}"))?;
            }
        }
        crate::sublayers::validate(self)?;
        crate::objects::validate(self)?;
        Ok(())
    }
}

fn number(value: &str) -> Result<f64, String> {
    value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("'{}' is not a number", value.trim()))
}

fn whole(value: &str) -> Result<u64, String> {
    value
        .trim()
        .parse::<u64>()
        .map_err(|_| format!("'{}' is not a whole number", value.trim()))
}

fn air_command(value: &str) -> Result<Option<u8>, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "none" => Ok(None),
        "m7" => Ok(Some(7)),
        "m8" => Ok(Some(8)),
        _ => Err(format!("'{}' is not none, m7 or m8", value.trim())),
    }
}

fn preview_theme(value: &str) -> Result<PreviewTheme, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "normal" => Ok(PreviewTheme::Normal),
        "goggles_450nm" => Ok(PreviewTheme::Goggles450),
        _ => Err(format!("'{}' is not normal or goggles_450nm", value.trim())),
    }
}

fn laser_mode(value: &str) -> Result<LaserMode, String> {
    LaserMode::from_word(value).ok_or_else(|| {
        format!(
            "'{}' is not m4 (dynamic power) or m3 (constant power)",
            value.trim()
        )
    })
}

/// The class of a laser, or `none` when it is not said.
fn laser_class(value: &str) -> Result<Option<LaserClass>, String> {
    if value.trim().eq_ignore_ascii_case("none") {
        return Ok(None);
    }
    LaserClass::from_word(value).map(Some).ok_or_else(|| {
        format!(
            "'{}' is not a class of laser (1, 1C, 1M, 2, 2M, 3R, 3B, 4 or none)",
            value.trim()
        )
    })
}

fn switch(value: &str) -> Result<bool, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "yes" | "1" => Ok(true),
        "off" | "false" | "no" | "0" => Ok(false),
        other => Err(format!("'{other}' is not on or off")),
    }
}

fn to_usize(v: u64) -> Result<usize, String> {
    usize::try_from(v).map_err(|_| format!("{v} is too large"))
}

fn set_layer(p: &mut LayerParams, key: &str, value: &str) -> Result<(), String> {
    match key {
        "mode" => {
            p.mode = LayerMode::from_word(value)
                .ok_or_else(|| format!("'{}' is not cut, engrave or skip", value.trim()))?
        }
        "power" => p.power_percent = number(value)?,
        "speed" => p.speed_mm_min = number(value)?,
        "passes" => {
            p.passes =
                u32::try_from(whole(value)?).map_err(|_| "passes is too large".to_string())?
        }
        "focus_step" => p.focus_step_mm = number(value)?,
        "kerf" => p.kerf_mm = number(value)?,
        "kerf_side" => {
            p.kerf_side = KerfSide::from_word(value)
                .ok_or_else(|| format!("'{}' is not none, auto, inside or outside", value.trim()))?
        }
        "tabs" => {
            p.tabs = u32::try_from(whole(value)?).map_err(|_| "tabs is too large".to_string())?
        }
        "tab_width" => p.tab_width_mm = number(value)?,
        "perf_cut" => p.perf_cut_mm = number(value)?,
        "perf_gap" => p.perf_gap_mm = number(value)?,
        "hatch_angle" => p.hatch_angle_deg = number(value)?,
        "hatch_spacing" => p.hatch_spacing_mm = number(value)?,
        "hatch_cross" => p.hatch_cross = switch(value)?,
        "air" => p.air = switch(value)?,
        "order" => p.order = number(value)?.clamp(-1_000_000.0, 1_000_000.0) as i32,
        _ => return Err(format!("'{key}' is not a setting of a layer")),
    }
    Ok(())
}

/// The folders of a `[paths]` value: names separated by `;`, with the spaces around each taken off and the empty ones left out.
fn folders(value: &str) -> Vec<String> {
    value
        .split(';')
        .map(str::trim)
        .filter(|f| !f.is_empty())
        .map(str::to_string)
        .collect()
}

fn set_global(s: &mut Settings, section: &str, key: &str, value: &str) -> Result<(), String> {
    let lim: &mut Limits = &mut s.read.limits;
    match (section, key) {
        ("limits", "max_file_bytes") => lim.max_file_bytes = to_usize(whole(value)?)?,
        ("limits", "max_depth") => lim.max_depth = to_usize(whole(value)?)?,
        ("limits", "max_nodes") => lim.max_nodes = to_usize(whole(value)?)?,
        ("limits", "max_shapes") => lim.max_shapes = to_usize(whole(value)?)?,
        ("limits", "max_points") => lim.max_points = to_usize(whole(value)?)?,
        ("limits", "max_curve_segments") => lim.max_curve_segments = to_usize(whole(value)?)?,
        ("limits", "max_coordinate_mm") => lim.max_coordinate_mm = number(value)?,
        ("limits", "max_bitmaps") => lim.max_bitmaps = to_usize(whole(value)?)?,
        ("limits", "max_bitmap_bytes") => lim.max_bitmap_bytes = to_usize(whole(value)?)?,
        ("limits", "max_bitmap_pixels") => lim.max_bitmap_pixels = to_usize(whole(value)?)?,
        ("limits", "max_csv_bytes") => lim.max_csv_bytes = to_usize(whole(value)?)?,
        ("limits", "max_csv_rows") => lim.max_csv_rows = to_usize(whole(value)?)?,
        ("limits", "max_csv_columns") => lim.max_csv_columns = to_usize(whole(value)?)?,
        ("limits", "max_ms") => lim.max_ms = whole(value)?,
        ("read", "dpi") => s.read.dpi = number(value)?,
        ("read", "tolerance_mm") => s.read.tolerance_mm = number(value)?,
        ("read", "dxf_unit_mm") => s.read.dxf_unit_mm = number(value)?,
        ("read", "lbrn2_flip_y") => s.read.lbrn2_flip_y = switch(value)?,
        ("read", "dxf_hatch_fill") => s.read.dxf_hatch_fill = switch(value)?,
        ("read", "group_by") => {
            s.group_by = GroupBy::from_word(value)
                .ok_or_else(|| format!("'{}' is not auto, layer or color", value.trim()))?
        }
        ("read", "align") => {
            s.align = match value.trim().to_ascii_lowercase().as_str() {
                "bbox" => Align::Bbox,
                "page" => Align::Page,
                other => return Err(format!("'{other}' is not bbox or page")),
            }
        }
        ("order", "join_tolerance_mm") => s.join_tolerance_mm = number(value)?,
        ("order", "join_max_paths") => s.join_max_paths = to_usize(whole(value)?)?,
        ("order", "order_max_items") => s.order_max_items = to_usize(whole(value)?)?,
        ("order", "containment_max_items") => s.containment_max_items = to_usize(whole(value)?)?,
        ("order", "two_opt") => s.two_opt = switch(value)?,
        ("order", "merge_doubled") => s.merge_doubled = switch(value)?,
        ("order", "two_opt_max_items") => s.two_opt_max_items = to_usize(whole(value)?)?,
        ("order", "two_opt_budget") => s.two_opt_budget = whole(value)?,
        ("offset", "max_points") => s.offset_max_points = to_usize(whole(value)?)?,
        ("hatch", "max_lines") => s.max_hatch_lines = to_usize(whole(value)?)?,
        ("machine", "s_max") => {
            s.machine.s_max =
                u32::try_from(whole(value)?).map_err(|_| "s_max is too large".to_string())?
        }
        ("machine", "overscan_mm") => s.machine.overscan_mm = number(value)?,
        ("machine", "rapid_mm_min") => s.machine.rapid_mm_min = number(value)?,
        ("machine", "laser_watts") => s.machine.laser_watts = number(value)?,
        ("machine", "laser_mode") => s.machine.laser_mode = laser_mode(value)?,
        ("machine", "preview_theme") => s.machine.preview_theme = preview_theme(value)?,
        ("machine", "air_command") => s.machine.air_command = air_command(value)?,
        ("machine", "laser_class") => s.machine.laser_class = laser_class(value)?,
        ("machine", "origin_x") => s.machine.origin.0 = number(value)?,
        ("machine", "origin_y") => s.machine.origin.1 = number(value)?,
        ("machine", "focus_z_mm") => s.machine.focus_z_mm = number(value)?,
        ("machine", "bed_x_mm") => {
            let v = number(value)?;
            let y = s.machine.bed_mm.map_or(0.0, |b| b.1);
            s.machine.bed_mm = (v > 0.0 || y > 0.0).then_some((v, y));
        }
        ("machine", "bed_y_mm") => {
            let v = number(value)?;
            let x = s.machine.bed_mm.map_or(0.0, |b| b.0);
            s.machine.bed_mm = (v > 0.0 || x > 0.0).then_some((x, v));
        }
        ("focus", "z_start_mm") => s.focus.z_start_mm = number(value)?,
        ("focus", "z_step_mm") => s.focus.z_step_mm = number(value)?,
        ("focus", "steps") => {
            s.focus.steps =
                u32::try_from(whole(value)?).map_err(|_| "steps is too large".to_string())?
        }
        ("focus", "length_mm") => s.focus.length_mm = number(value)?,
        ("focus", "spacing_mm") => s.focus.spacing_mm = number(value)?,
        ("focus", "feed_mm_min") => s.focus.feed_mm_min = number(value)?,
        ("focus", "power_percent") => s.focus.power_percent = number(value)?,
        ("tone", "gamma") => s.tone.gamma = number(value)?,
        ("tone", "contrast") => s.tone.contrast = number(value)?,
        ("tone", "brightness") => s.tone.brightness = number(value)?,
        ("tone", "invert") => s.tone.invert = switch(value)?,
        ("tone", "auto_level") => s.tone.auto_level = switch(value)?,
        ("send", "max_power_percent") => s.send.max_power_percent = number(value)?,
        ("grbl", "serial") => s.grbl.serial = switch(value)?,
        ("grbl", "serial_baud") => {
            s.grbl.serial_baud = u32::try_from(whole(value)?)
                .map_err(|_| "serial_baud is too large".to_string())?
        }
        ("grbl", "serial_settle_ms") => s.grbl.serial_settle_ms = whole(value)?,
        ("raster", "grayscale") => s.raster.grayscale = switch(value)?,
        ("raster", "min_power_percent") => s.raster.min_power_percent = number(value)?,
        ("raster", "one_way") => s.raster.one_way = switch(value)?,
        ("raster", "scan_offset_mm") => s.raster.scan_offset_mm = number(value)?,
        ("raster", "dot_correction_mm") => s.raster.dot_correction_mm = number(value)?,
        ("journal", "auto") => s.journal.auto = switch(value)?,
        ("macros", "file") => {
            let v = value.trim();
            s.macros_file = if v == "none" { String::new() } else { v.to_string() };
        }
        ("presets", "book") => {
            let v = value.trim();
            s.presets_book = if v == "none" { String::new() } else { v.to_string() };
        }
        ("journal", "file") => {
            let v = value.trim();
            s.journal.file = if v == "none" { String::new() } else { v.to_string() };
        }
        ("interlocks", "estop") => {
            s.interlocks.estop = Interlocks::estop_from_word(value)
                .ok_or_else(|| format!("'{}' is not released or pressed", value.trim()))?
        }
        ("interlocks", "enclosure") => {
            s.interlocks.enclosure = Interlocks::enclosure_from_word(value)
                .ok_or_else(|| format!("'{}' is not closed, open or unknown", value.trim()))?
        }
        ("interlocks", "air_assist") => {
            s.interlocks.air_assist = Interlocks::air_assist_from_word(value)
                .ok_or_else(|| format!("'{}' is not on, off or unknown", value.trim()))?
        }
        ("interlocks", "require_enclosure") => s.interlocks.require_enclosure = switch(value)?,
        ("interlocks", "require_air_assist") => s.interlocks.require_air_assist = switch(value)?,
        ("interlocks", "cooling") => {
            s.interlocks.cooling = Interlocks::cooling_from_word(value)
                .ok_or_else(|| format!("'{}' is not on, off or unknown", value.trim()))?
        }
        ("interlocks", "require_cooling") => s.interlocks.require_cooling = switch(value)?,
        ("interlocks", "first_run") => {
            s.interlocks.first_run_done = Interlocks::first_run_from_word(value)
                .ok_or_else(|| format!("'{}' is not done or pending", value.trim()))?
        }
        ("interlocks", "require_first_run") => s.interlocks.require_first_run = switch(value)?,
        ("camera", "columns") => {
            s.camera.columns =
                u32::try_from(whole(value)?).map_err(|_| "columns is too large".to_string())?
        }
        ("camera", "rows") => {
            s.camera.rows =
                u32::try_from(whole(value)?).map_err(|_| "rows is too large".to_string())?
        }
        ("camera", "pitch_mm") => s.camera.pitch_mm = number(value)?,
        ("camera", "first_x_mm") => s.camera.first_mm.0 = number(value)?,
        ("camera", "first_y_mm") => s.camera.first_mm.1 = number(value)?,
        ("camera", "max_error_px") => s.camera.max_error_px = number(value)?,
        ("verify", "overscan_mm") => s.verify.overscan_mm = number(value)?,
        ("verify", "arc_tolerance_mm") => s.verify.arc_tolerance_mm = number(value)?,
        ("verify", "s_max_mismatch_warns") => s.verify.s_max_mismatch_warns = switch(value)?,
        ("paths", "allowed") => s.paths.allowed = folders(value),
        ("calibrate", "steps") => {
            s.calibrate.steps =
                u32::try_from(whole(value)?).map_err(|_| "steps is too large".to_string())?
        }
        ("calibrate", "spread_percent") => s.calibrate.spread_percent = number(value)?,
        ("calibrate", "labels") => s.calibrate.labels = switch(value)?,
        ("calibrate", "label_mm") => s.calibrate.label_mm = number(value)?,
        ("calibrate", "min_power_percent") => s.calibrate.min_power_percent = number(value)?,
        ("calibrate", "min_feed_mm_min") => s.calibrate.min_feed_mm_min = number(value)?,
        ("text", "height_mm") => s.text.height_mm = number(value)?,
        ("text", "max_height_mm") => s.text.max_height_mm = number(value)?,
        ("text", "spacing_percent") => s.text.spacing_percent = number(value)?,
        ("text", "line_spacing_percent") => s.text.line_spacing_percent = number(value)?,
        ("text", "power_percent") => s.text.power_percent = number(value)?,
        ("text", "speed_mm_min") => s.text.speed_mm_min = number(value)?,
        ("text", "passes") => {
            s.text.passes =
                u32::try_from(whole(value)?).map_err(|_| "passes is too large".to_string())?
        }
        ("text", "max_chars") => {
            s.text.max_chars =
                u32::try_from(whole(value)?).map_err(|_| "max_chars is too large".to_string())?
        }
        ("qr", "module_mm") => s.qr.module_mm = number(value)?,
        ("qr", "line_mm") => s.qr.line_mm = number(value)?,
        ("qr", "power_percent") => s.qr.power_percent = number(value)?,
        ("qr", "speed_mm_min") => s.qr.speed_mm_min = number(value)?,
        ("qr", "passes") => {
            s.qr.passes =
                u32::try_from(whole(value)?).map_err(|_| "passes is too large".to_string())?
        }
        ("qr", "max_bytes") => {
            s.qr.max_bytes =
                u32::try_from(whole(value)?).map_err(|_| "max_bytes is too large".to_string())?
        }
        ("qr", "max_version") => {
            s.qr.max_version =
                u32::try_from(whole(value)?).map_err(|_| "max_version is too large".to_string())?
        }
        ("qr", "ecc") => {
            s.qr.ecc = QrEcc::from_word(value)
                .ok_or_else(|| format!("'{}' is not L, M, Q or H", value.trim()))?
        }
        ("qr", "max_size_mm") => s.qr.max_size_mm = number(value)?,
        ("qr", "max_lines") => {
            s.qr.max_lines =
                u32::try_from(whole(value)?).map_err(|_| "max_lines is too large".to_string())?
        }
        ("qr", "invert") => s.qr.invert = switch(value)?,
        ("qr", "overscan_mm") => s.qr.overscan_mm = number(value)?,
        ("qr", "mirror") => s.qr.mirror = switch(value)?,
        ("qr", "max_minutes") => s.qr.max_minutes = number(value)?,
        ("qr", "border_modules") => {
            s.qr.border_modules = u32::try_from(whole(value)?)
                .map_err(|_| "border_modules is too large".to_string())?
        }
        ("marks", "arm_mm") => s.marks.arm_mm = number(value)?,
        ("marks", "margin_mm") => s.marks.margin_mm = number(value)?,
        ("marks", "power_percent") => s.marks.power_percent = number(value)?,
        ("marks", "speed_mm_min") => s.marks.speed_mm_min = number(value)?,
        ("marks", "passes") => {
            s.marks.passes =
                u32::try_from(whole(value)?).map_err(|_| "passes is too large".to_string())?
        }
        ("marks", "centre_cross") => s.marks.centre_cross = switch(value)?,
        ("barcode", "module_mm") => s.barcode.module_mm = number(value)?,
        ("barcode", "height_mm") => s.barcode.height_mm = number(value)?,
        ("barcode", "line_mm") => s.barcode.line_mm = number(value)?,
        ("barcode", "power_percent") => s.barcode.power_percent = number(value)?,
        ("barcode", "speed_mm_min") => s.barcode.speed_mm_min = number(value)?,
        ("barcode", "passes") => {
            s.barcode.passes =
                u32::try_from(whole(value)?).map_err(|_| "passes is too large".to_string())?
        }
        ("barcode", "max_chars") => {
            s.barcode.max_chars =
                u32::try_from(whole(value)?).map_err(|_| "max_chars is too large".to_string())?
        }
        ("barcode", "max_width_mm") => s.barcode.max_width_mm = number(value)?,
        ("barcode", "max_lines") => {
            s.barcode.max_lines =
                u32::try_from(whole(value)?).map_err(|_| "max_lines is too large".to_string())?
        }
        ("barcode", "max_minutes") => s.barcode.max_minutes = number(value)?,
        ("barcode", "mirror") => s.barcode.mirror = switch(value)?,
        ("server", "server_address") => s.server.server_address = value.trim().to_string(),
        ("server", "server_token") => s.server.server_token = value.trim().to_string(),
        ("server", "server_machine") => s.server.server_machine = value.trim().to_string(),
        ("server", "server_timeout_s") => s.server.server_timeout_s = whole(value)?,
        ("server", "server_retries") => {
            s.server.server_retries = u32::try_from(whole(value)?)
                .map_err(|_| "server_retries is too large".to_string())?
        }
        ("server", "server_mdns") => s.server.server_mdns = switch(value)?,
        ("server", "server_station_key") => {
            let key = value.trim();
            if !key.is_empty() && (!key.starts_with("eh3dst_") || key.chars().any(char::is_whitespace)) {
                return Err("server_station_key must be the key of a station (eh3dst_...) with no space".to_string());
            }
            s.server.server_station_key = key.to_string()
        }
        ("server", "server_plain_any_host") => s.server.server_plain_any_host = switch(value)?,
        ("server", "server_tls_pin") => {
            let mut link = eh3d_serverclient::Settings::default();
            link.set("server_tls_pin", value).map_err(|e| e.to_string())?;
            s.server.server_tls_pin = link.server_tls_pin.join(",")
        }
        ("server", "server_tls_pinning") => s.server.server_tls_pinning = switch(value)?,
        // the one switch of the keychain of the client of the suite, read with its rules
        ("server", "server_token_keychain") => {
            let mut link = eh3d_serverclient::Settings::default();
            link.set(eh3d_serverclient::KEYCHAIN_KEY, value)
                .map_err(|e| e.to_string())?;
            s.server.server_token_keychain = link.server_token_keychain
        }
        ("test_fire", "button") => s.test_fire.button = switch(value)?,
        ("test_fire", "power_percent") => s.test_fire.power_percent = number(value)?,
        ("test_fire", "pulse_s") => s.test_fire.pulse_s = number(value)?,
        ("test_fire", "max_hold_s") => s.test_fire.max_hold_s = number(value)?,
        ("text", "max_minutes") => s.text.max_minutes = number(value)?,
        ("text", "mirror") => s.text.mirror = switch(value)?,
        ("text", "align") => {
            s.text.align = TextAlign::from_word(value)
                .ok_or_else(|| format!("'{}' is not left, center or right", value.trim()))?
        }
        ("trace", "threshold") => {
            s.trace.threshold = u8::try_from(whole(value)?)
                .map_err(|_| "trace threshold must be from 0 to 255".to_string())?
        }
        ("trace", "invert") => s.trace.invert = switch(value)?,
        ("trace", "simplify_mm") => s.trace.simplify_mm = number(value)?,
        ("trace", "min_area_mm2") => s.trace.min_area_mm2 = number(value)?,
        ("trace", "max_pixels") => s.trace.max_pixels = to_usize(whole(value)?)?,
        ("trace", "max_contours") => s.trace.max_contours = to_usize(whole(value)?)?,
        ("trace", "max_segments") => s.trace.max_segments = to_usize(whole(value)?)?,
        ("frame", "feed_mm_min") => s.frame.feed_mm_min = number(value)?,
        ("frame", "laps") => {
            s.frame.laps =
                u32::try_from(whole(value)?).map_err(|_| "laps is too large".to_string())?
        }
        ("frame", "margin_mm") => s.frame.margin_mm = number(value)?,
        ("frame", "pilot_percent") => s.frame.pilot_percent = number(value)?,
        ("frame", "max_pilot_percent") => s.frame.max_pilot_percent = number(value)?,
        ("job", "anchor") => {
            s.job.anchor = Anchor::from_word(value).ok_or_else(|| {
                format!(
                    "'{}' is not bottom_left, bottom, bottom_right, left, center, right, top_left, top or top_right",
                    value.trim()
                )
            })?
        }
        ("job", "accel_mm_s2") => s.job.accel_mm_s2 = number(value)?,
        ("live", "power_min_percent") => s.live.power_min_percent = number(value)?,
        ("live", "power_max_percent") => s.live.power_max_percent = number(value)?,
        ("live", "speed_min_percent") => s.live.speed_min_percent = number(value)?,
        ("live", "speed_max_percent") => s.live.speed_max_percent = number(value)?,
        ("machine", "max_power_percent") => s.machine.max_power_percent = number(value)?,
        ("machine", "max_speed_mm_min") => s.machine.max_speed_mm_min = number(value)?,
        ("machine", "profile") => s.profile = Some(value.trim().to_lowercase()),
        ("machine", "max_passes") => {
            s.machine.max_passes =
                u32::try_from(whole(value)?).map_err(|_| "max_passes is too large".to_string())?
        }
        _ => return Err(format!("'{key}' is not a setting of [{section}]")),
    }
    Ok(())
}

fn set_profile(p: &mut Profile, key: &str, value: &str) -> Result<(), String> {
    match key {
        "travel_x_mm" => p.travel_x_mm = Some(number(value)?),
        "travel_y_mm" => p.travel_y_mm = Some(number(value)?),
        "max_power_percent" => p.max_power_percent = Some(number(value)?),
        "max_speed_mm_min" => p.max_speed_mm_min = Some(number(value)?),
        "s_max" => {
            p.s_max =
                Some(u32::try_from(whole(value)?).map_err(|_| "s_max is too large".to_string())?)
        }
        "laser_watts" => p.laser_watts = Some(number(value)?),
        "laser_mode" => p.laser_mode = Some(laser_mode(value)?),
        "laser_class" => p.laser_class = laser_class(value)?,
        _ => return Err(format!("'{key}' is not a setting of a profile")),
    }
    Ok(())
}

fn set_zone(z: &mut Zone, key: &str, value: &str) -> Result<(), String> {
    match key {
        "x_mm" => z.x_mm = number(value)?,
        "y_mm" => z.y_mm = number(value)?,
        "width_mm" => z.width_mm = number(value)?,
        "height_mm" => z.height_mm = number(value)?,
        "margin_mm" => z.margin_mm = number(value)?,
        "kind" => {
            z.kind = ZoneKind::from_word(value)
                .ok_or_else(|| format!("'{}' is not no_burn or no_go", value.trim()))?
        }
        _ => return Err(format!("'{key}' is not a setting of a zone")),
    }
    Ok(())
}

/// The place of the sub-layer that a section names (`LAYER/LABEL`), made from the settings of its layer when it is new. The layer must have a section of its own.
fn sublayer_at(s: &mut Settings, name: &str) -> Result<usize, String> {
    let (layer, label) = crate::sublayers::split_name(name)
        .map_err(|e| format!("[sublayer {}]: {e}", name.trim()))?;
    if let Some(i) = s
        .sublayers
        .iter()
        .position(|x| x.layer == layer && x.label == label)
    {
        return Ok(i);
    }
    if s.sublayers.len() >= MAX_SUBLAYERS {
        return Err(format!("more than {MAX_SUBLAYERS} sub-layers"));
    }
    if !s.layers.iter().any(|(n, _)| *n == layer) {
        return Err(format!(
            "[sublayer {layer}/{label}]: the layer '{layer}' has no [layer {layer}] section"
        ));
    }
    let params = s.params_for(&layer);
    s.sublayers.push(SubLayer {
        layer,
        label,
        params,
    });
    Ok(s.sublayers.len() - 1)
}

/// The value of `[presets] book` that names the book in the settings folder of the user.
pub const DEFAULT_BOOK: &str = "default";

/// The start of every key the frame of the window writes in the settings file; the reader leaves these lines alone.
pub const DOCK_KEY_PREFIX: &str = "dock.";

/// The lines of a section of a layer or of a sub-layer, with every setting written, so that what is read back is exactly `p`.
fn layer_section(head: &str, p: &LayerParams) -> String {
    let on = if p.hatch_cross { "on" } else { "off" };
    let air = if p.air { "on" } else { "off" };
    format!(
        "[{head}]\nmode = {}\npower = {}\nspeed = {}\npasses = {}\nfocus_step = {}\nkerf = {}\nkerf_side = {}\ntabs = {}\ntab_width = {}\nperf_cut = {}\nperf_gap = {}\nhatch_angle = {}\nhatch_spacing = {}\nhatch_cross = {on}\nair = {air}\norder = {}\n",
        p.mode.word(),
        p.power_percent,
        p.speed_mm_min,
        p.passes,
        p.focus_step_mm,
        p.kerf_mm,
        p.kerf_side.word(),
        p.tabs,
        p.tab_width_mm,
        p.perf_cut_mm,
        p.perf_gap_mm,
        p.hatch_angle_deg,
        p.hatch_spacing_mm,
        p.order,
    )
}

/// The text of a settings file with the sub-layers of the layers `drawn` replaced by `passes`, and the settings it reads as. A layer of `worked` with no `[layer]` section gets one (a
/// sub-layer needs it). Every other line stays as it was: comments, the lines of the frame of the window and the sub-layers of layers that are not drawn. The text that comes out is read
/// again and refused unless it says exactly that and nothing else changed.
pub fn with_passes(
    text: &str,
    drawn: &[String],
    worked: &[(String, LayerParams)],
    passes: &[SubLayer],
) -> Result<(String, Settings), String> {
    let (bom, text) = match text.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", text),
    };
    let mut want = parse(text)?;
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = String::new();
    let mut dropping = false;
    for line in text.lines() {
        let t = line.trim();
        if let Some(head) = t.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
            let (word, rest) = head
                .trim()
                .split_once(char::is_whitespace)
                .unwrap_or((head.trim(), ""));
            dropping = word.eq_ignore_ascii_case("sublayer")
                && crate::sublayers::split_name(rest)
                    .is_ok_and(|(layer, _)| drawn.contains(&layer));
            if dropping {
                continue;
            }
        } else if dropping && !t.starts_with('#') && !t.starts_with(';') {
            let kept = t.split_once('=').is_some_and(|(k, _)| {
                k.trim().starts_with(DOCK_KEY_PREFIX)
                    || k.trim().starts_with(crate::userkeys::PREFIX)
                    || eh3d_attachpanel::PanelLimits::is_key(k)
            });
            if !t.is_empty() && !kept {
                continue;
            }
        }
        out.push_str(line);
        out.push_str(newline);
    }
    let mut added = String::new();
    for (layer, params) in worked {
        if !want.layers.iter().any(|(n, _)| n == layer) {
            added.push('\n');
            added.push_str(&layer_section(&format!("layer {layer}"), params));
            want.layers.push((layer.clone(), *params));
        }
    }
    want.sublayers.retain(|sub| !drawn.contains(&sub.layer));
    for sub in passes {
        added.push('\n');
        added.push_str(&layer_section(
            &format!("sublayer {}/{}", sub.layer, sub.label),
            &sub.params,
        ));
        want.sublayers.push(sub.clone());
    }
    out.push_str(&added.replace('\n', newline));
    let read = parse(&out)?;
    if read != want {
        return Err(
            "the passes cannot be written so that the file reads back as meant: the name of a layer may not fit a section"
                .to_string(),
        );
    }
    Ok((format!("{bom}{out}"), read))
}

/// Reads the text of a settings file. The values are checked, so a file that gives a power of 500 % is refused here.
pub fn parse(text: &str) -> Result<Settings, String> {
    parse_text(text, None)
}

/// The same for the settings kept in a project, which may be written by a newer version: a key that is not known, in a section that is,
/// is left out and told (one line each) instead of refusing the file. Every known key is held to the same rules, and so is a file of
/// the person on disk, which is read with [`parse`].
pub fn parse_project(text: &str) -> Result<(Settings, Vec<String>), String> {
    let mut unknown = Vec::new();
    let settings = parse_text(text, Some(&mut unknown))?;
    Ok((settings, unknown))
}

fn parse_text(text: &str, mut unknown: Option<&mut Vec<String>>) -> Result<Settings, String> {
    struct Entry<'a> {
        section: String,
        line: usize,
        key: &'a str,
        value: &'a str,
    }
    let mut entries: Vec<Entry> = Vec::new();
    let mut named: Vec<String> = Vec::new();
    let mut named_profiles: Vec<String> = Vec::new();
    let mut named_zones: Vec<String> = Vec::new();
    let mut named_subs: Vec<String> = Vec::new();
    let mut section = String::new();
    let mut panel = eh3d_attachpanel::PanelLimits::default();
    for (n, raw) in text.lines().enumerate() {
        let line = n + 1;
        let t = raw.trim();
        if t.is_empty() || t.starts_with('#') || t.starts_with(';') {
            continue;
        }
        // the lines of the frame of the window (`dock.*`: the arrangement of the panels) and of the keys (`key.*`) belong to the window, which keeps them as it found them
        if t.split_once('=').is_some_and(|(k, _)| {
            let k = k.trim();
            k.starts_with(DOCK_KEY_PREFIX) || k.starts_with(crate::userkeys::PREFIX)
        }) {
            continue;
        }
        // the limits of the panel of the attachments are written as in every program of the suite, wherever in the file
        if let Some((key, value)) = t.split_once('=') {
            if eh3d_attachpanel::PanelLimits::is_key(key) {
                if !panel.apply(key, value) {
                    if let Some(list) = unknown.as_deref_mut() {
                        if !eh3d_attachpanel::PanelLimits::default().apply(key, "1") {
                            list.push(format!(
                                "line {line}: '{}' is not a limit of the attachments",
                                key.trim()
                            ));
                            continue;
                        }
                    }
                    return Err(format!(
                        "line {line}: '{}' is not a limit of the attachments or its value is not a whole number from 1 to 4096",
                        key.trim()
                    ));
                }
                continue;
            }
        }
        if let Some(head) = t.strip_prefix('[') {
            let head = head
                .strip_suffix(']')
                .ok_or_else(|| format!("line {line}: a section is not closed with ]"))?
                .trim();
            let (word, rest) = head.split_once(char::is_whitespace).unwrap_or((head, ""));
            let word = word.to_ascii_lowercase();
            section = match word.as_str() {
                "limits" | "read" | "order" | "offset" | "hatch" | "machine" | "frame" | "focus" | "trace" | "tone" | "raster" | "verify" | "paths" | "calibrate" | "text" | "qr" | "barcode" | "marks" | "server" | "send" | "test_fire" | "journal" | "macros" | "presets" | "grbl" | "interlocks" | "camera" | "job" | "live" | "defaults" if rest.trim().is_empty() => word,
                "layer" if !rest.trim().is_empty() => {
                    named.push(rest.trim().to_lowercase());
                    format!("layer {}", rest.trim().to_lowercase())
                }
                "profile" if !rest.trim().is_empty() => {
                    named_profiles.push(rest.trim().to_lowercase());
                    format!("profile {}", rest.trim().to_lowercase())
                }
                "zone" if !rest.trim().is_empty() => {
                    named_zones.push(rest.trim().to_lowercase());
                    format!("zone {}", rest.trim().to_lowercase())
                }
                "sublayer" if !rest.trim().is_empty() => {
                    named_subs.push(rest.trim().to_lowercase());
                    format!("sublayer {}", rest.trim().to_lowercase())
                }
                _ => return Err(format!("line {line}: '[{head}]' is not a section (limits, read, order, offset, hatch, machine, frame, focus, trace, tone, raster, verify, paths, calibrate, text, qr, barcode, marks, server, send, test_fire, journal, presets, grbl, interlocks, camera, job, live, defaults, layer NAME, sublayer LAYER/LABEL, profile NAME or zone NAME)")),
            };
            continue;
        }
        let (key, value) = t
            .split_once('=')
            .ok_or_else(|| format!("line {line}: a setting is written key = value"))?;
        if section.is_empty() {
            return Err(format!(
                "line {line}: a setting is outside of every section"
            ));
        }
        entries.push(Entry {
            section: section.clone(),
            line,
            key: key.trim(),
            value: value.trim(),
        });
    }
    let mut s = Settings {
        panel,
        ..Settings::default()
    };
    // the answer of a setter: a key that is not known is only told when the file comes from a project
    let mut checked = |result: Result<(), String>, key: &str, line: usize| match result {
        Ok(()) => Ok(()),
        Err(m) => match unknown.as_deref_mut() {
            Some(list) if m.starts_with(&format!("'{key}' is not a setting of ")) => {
                list.push(format!("line {line}: {m}"));
                Ok(())
            }
            _ => Err(format!("line {line}: {m}")),
        },
    };
    for e in entries.iter().filter(|e| e.section == "defaults") {
        checked(set_layer(&mut s.defaults, e.key, e.value), e.key, e.line)?;
    }
    for e in &entries {
        if e.section == "defaults" || e.section.starts_with("sublayer ") {
            continue;
        }
        if let Some(name) = e.section.strip_prefix("profile ") {
            let at = match s.profiles.iter().position(|p| p.name == name) {
                Some(i) => i,
                None => {
                    if s.profiles.len() >= MAX_PROFILES {
                        return Err(format!(
                            "line {}: more than {MAX_PROFILES} profiles",
                            e.line
                        ));
                    }
                    s.profiles.push(Profile {
                        name: name.to_string(),
                        ..Profile::default()
                    });
                    s.profiles.len() - 1
                }
            };
            checked(
                set_profile(&mut s.profiles[at], e.key, e.value),
                e.key,
                e.line,
            )?;
        } else if let Some(name) = e.section.strip_prefix("zone ") {
            let at = match s.zones.iter().position(|z| z.name == name) {
                Some(i) => i,
                None => {
                    if s.zones.len() >= MAX_ZONES {
                        return Err(format!("line {}: more than {MAX_ZONES} zones", e.line));
                    }
                    s.zones.push(Zone {
                        name: name.to_string(),
                        ..Zone::default()
                    });
                    s.zones.len() - 1
                }
            };
            checked(set_zone(&mut s.zones[at], e.key, e.value), e.key, e.line)?;
        } else if let Some(name) = e.section.strip_prefix("layer ") {
            let at = match s.layers.iter().position(|(n, _)| n == name) {
                Some(i) => i,
                None => {
                    if s.layers.len() >= MAX_LAYERS {
                        return Err(format!("line {}: more than {MAX_LAYERS} layers", e.line));
                    }
                    s.layers.push((name.to_string(), s.defaults));
                    s.layers.len() - 1
                }
            };
            checked(
                set_layer(&mut s.layers[at].1, e.key, e.value),
                e.key,
                e.line,
            )?;
        } else {
            checked(
                set_global(&mut s, &e.section, e.key, e.value),
                e.key,
                e.line,
            )?;
        }
    }
    // a profile section with no key still names the profile
    for name in named_profiles {
        if !s.profiles.iter().any(|p| p.name == name) {
            if s.profiles.len() >= MAX_PROFILES {
                return Err(format!("more than {MAX_PROFILES} profiles"));
            }
            s.profiles.push(Profile {
                name,
                ..Profile::default()
            });
        }
    }
    // a zone section with no key still names the zone (and is refused: it has no size)
    for name in named_zones {
        if !s.zones.iter().any(|z| z.name == name) {
            if s.zones.len() >= MAX_ZONES {
                return Err(format!("more than {MAX_ZONES} zones"));
            }
            s.zones.push(Zone {
                name,
                ..Zone::default()
            });
        }
    }
    // the profile that was chosen is the machine
    s.base_machine = s.machine;
    if let Some(name) = s.profile.clone() {
        s.apply_profile(&name)?;
    }
    // a layer section with no key still names the layer, with the defaults
    for name in named {
        if !s.layers.iter().any(|(n, _)| *n == name) {
            if s.layers.len() >= MAX_LAYERS {
                return Err(format!("more than {MAX_LAYERS} layers"));
            }
            s.layers.push((name, s.defaults));
        }
    }
    // the extra passes start from the layer they work, so they are read when every layer is known
    for e in entries
        .iter()
        .filter(|e| e.section.starts_with("sublayer "))
    {
        let at = sublayer_at(&mut s, &e.section["sublayer ".len()..])
            .map_err(|m| format!("line {}: {m}", e.line))?;
        checked(
            set_layer(&mut s.sublayers[at].params, e.key, e.value),
            e.key,
            e.line,
        )?;
    }
    for name in named_subs {
        sublayer_at(&mut s, &name)?;
    }
    s.validate()?;
    Ok(s)
}

/// Reads a settings file.
pub fn load(path: &Path) -> Result<Settings, String> {
    let shown = path.display();
    let meta = std::fs::metadata(path).map_err(|e| format!("{shown}: {e}"))?;
    if meta.len() > MAX_CONFIG_BYTES {
        return Err(format!(
            "{shown}: the settings file is larger than {MAX_CONFIG_BYTES} bytes"
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{shown}: {e}"))?;
    let text = crate::vector::decode_text_or_empty(&bytes).map_err(|e| format!("{shown}: {e}"))?;
    parse(text).map_err(|e| format!("{shown}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_of_the_attachments_are_read_anywhere_and_a_project_never_changes_them() {
        let text = "attachments.max_mb = 16\n[machine]\ns_max = 500\nviewer.max_pdf_mb = 8\nviewer.max_preview_mb = 32\n";
        let mine = parse(text).unwrap();
        assert_eq!(mine.panel.attachments.max_attachment_bytes, 16 << 20);
        assert_eq!(mine.panel.viewer.max_pdf_bytes, 8 << 20);
        assert_eq!(mine.panel.viewer.max_preview_bytes, 32 << 20);
        assert_eq!(mine.machine.s_max, 500);
        for bad in [
            "attachments.max_mb = 0",
            "viewer.other = 4",
            "viewer.max_pdf_mb = x",
        ] {
            let e = parse(&format!("{bad}\n")).unwrap_err();
            assert!(e.contains("line 1") && e.contains("4096"), "{bad}: {e}");
        }
        let theirs = parse("attachments.max_mb = 4096\n").unwrap();
        let kept = crate::suitewin::keep_my_limits(&mine, theirs);
        assert_eq!(kept.panel, mine.panel);
    }

    #[test]
    fn the_tolerance_of_the_arcs_of_a_program_is_a_setting_with_a_range() {
        assert_eq!(
            Settings::default().verify.arc_tolerance_mm,
            crate::preview::DEFAULT_ARC_TOLERANCE_MM
        );
        let s = parse("[verify]\narc_tolerance_mm = 0.05\noverscan_mm = 2\n").unwrap();
        assert_eq!(s.verify.arc_tolerance_mm, 0.05);
        assert_eq!(s.verify.overscan_mm, 2.0);
        for bad in ["0", "0.0001", "1.5", "-1", "x"] {
            let e = parse(&format!("[verify]\narc_tolerance_mm = {bad}\n")).unwrap_err();
            assert!(
                e.contains("arc_tolerance_mm") || e.contains("number"),
                "{bad}: {e}"
            );
        }
    }

    #[test]
    fn a_zone_section_names_a_rectangle_and_what_it_forbids() {
        let s = parse(
            "[zone Clamp]\nx_mm = 10\ny_mm = 20\nwidth_mm = 30\nheight_mm = 5\nkind = no_burn\n[zone Camera]\nx_mm = 100\nwidth_mm = 10\nheight_mm = 10\n",
        )
        .unwrap();
        assert_eq!(s.zones.len(), 2);
        assert_eq!(s.zones[0].name, "clamp");
        assert_eq!(
            (
                s.zones[0].x_mm,
                s.zones[0].y_mm,
                s.zones[0].width_mm,
                s.zones[0].height_mm
            ),
            (10.0, 20.0, 30.0, 5.0)
        );
        assert_eq!(s.zones[0].kind, ZoneKind::NoBurn);
        // a zone with no kind said is the strongest one
        assert_eq!(s.zones[1].kind, ZoneKind::NoGo);
        assert_eq!(s.zones[1].y_mm, 0.0);
        // the same zone twice is one zone
        let t = parse("[zone a]\nwidth_mm = 1\n[zone A]\nheight_mm = 1\n").unwrap();
        assert_eq!(t.zones.len(), 1);
        assert!(Settings::default().zones.is_empty());
    }

    #[test]
    fn a_zone_that_forbids_nothing_or_is_written_wrong_is_refused() {
        for (text, reason) in [
            ("[zone a]\n", "width_mm"),
            ("[zone a]\nwidth_mm = 5\n", "height_mm"),
            ("[zone a]\nwidth_mm = 0\nheight_mm = 5\n", "width_mm"),
            (
                "[zone a]\nwidth_mm = 5\nheight_mm = 5\nkind = off\n",
                "no_burn or no_go",
            ),
            (
                "[zone a]\nwidth_mm = 5\nheight_mm = 5\ncolour = red\n",
                "not a setting of a zone",
            ),
            ("[zone a]\nwidth_mm = x\n", "not a number"),
            ("[zone]\nwidth_mm = 5\n", "not a section"),
        ] {
            let e = parse(text).unwrap_err();
            assert!(e.contains(reason), "{text:?}: {e}");
        }
        let many: String = (0..=crate::guard::MAX_ZONES)
            .map(|i| format!("[zone z{i}]\nwidth_mm = 1\nheight_mm = 1\n"))
            .collect();
        assert!(parse(&many).unwrap_err().contains("more than"));
    }

    #[test]
    fn the_example_of_the_zones_and_the_interlocks_is_a_valid_file() {
        let text = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/safety.cfg"),
        )
        .unwrap();
        let s = parse(&text).unwrap();
        assert_eq!(s.zones.len(), 2);
        assert_eq!(s.zones[0].kind, ZoneKind::NoBurn);
        assert_eq!(s.zones[1].kind, ZoneKind::NoGo);
        assert!(s.interlocks.problems().is_empty());
        assert!(s.interlocks.is_active());
    }

    #[test]
    fn what_is_sent_to_the_server_is_held_to_forty_percent_unless_the_file_says_another() {
        assert_eq!(Settings::default().send.max_power_percent, 40.0);
        let s = parse("[send]\nmax_power_percent = 55\n").unwrap();
        assert_eq!(s.send.max_power_percent, 55.0);
        for bad in ["0", "0.05", "100.5", "-3", "x"] {
            let e = parse(&format!("[send]\nmax_power_percent = {bad}\n")).unwrap_err();
            assert!(
                e.contains("max_power_percent") || e.contains("number"),
                "{bad}: {e}"
            );
        }
        // the limit of the machine is a different key and does not change it
        let m = parse("[machine]\nmax_power_percent = 20\n[defaults]\npower = 10\n").unwrap();
        assert_eq!(m.send.max_power_percent, 40.0);
    }

    #[test]
    fn the_interlocks_are_read_and_default_to_requiring_nothing() {
        let d = Settings::default().interlocks;
        assert!(!d.is_active());
        let s = parse(
            "[interlocks]\nestop = Pressed\nenclosure = closed\nair_assist = off\nrequire_enclosure = on\nrequire_air_assist = yes\n",
        )
        .unwrap();
        assert_eq!(s.interlocks.estop, crate::guard::Estop::Pressed);
        assert_eq!(s.interlocks.enclosure, crate::guard::Enclosure::Closed);
        assert_eq!(s.interlocks.air_assist, crate::guard::AirAssist::Off);
        assert!(s.interlocks.require_enclosure && s.interlocks.require_air_assist);
        for (text, reason) in [
            ("[interlocks]\nestop = maybe\n", "released or pressed"),
            (
                "[interlocks]\nenclosure = shut\n",
                "closed, open or unknown",
            ),
            ("[interlocks]\nair_assist = auto\n", "on, off or unknown"),
            ("[interlocks]\nrequire_enclosure = perhaps\n", "on or off"),
            (
                "[interlocks]\nlid = closed\n",
                "not a setting of [interlocks]",
            ),
        ] {
            let e = parse(text).unwrap_err();
            assert!(e.contains(reason), "{text:?}: {e}");
        }
    }

    #[test]
    fn the_defaults_are_valid() {
        Settings::default().validate().unwrap();
        assert_eq!(
            Settings::default().params_for("anything"),
            LayerParams::default()
        );
    }

    #[test]
    fn a_file_sets_the_globals_the_defaults_and_the_layers() {
        let s = parse(
            "# a note\n\
             [read]\ndpi = 72\ntolerance_mm = 0.02\ngroup_by = layer\nalign = page\n\
             [limits]\nmax_depth = 10\n\
             [order]\ntwo_opt = off\njoin_tolerance_mm = 0.05\n\
             [machine]\ns_max = 255\noverscan_mm = 3\norigin_x = 5\nbed_x_mm = 300\nbed_y_mm = 200\nlaser_watts = 10\n\
             [layer #FF0000]\nmode = cut\npower = 80\nspeed = 300\npasses = 2\nfocus_step = -0.5\nkerf = 0.2\nkerf_side = auto\ntabs = 4\ntab_width = 1.5\n\
             [defaults]\nspeed = 900\npower = 30\n\
             [layer Marks]\nmode = engrave\nhatch_angle = 45\nhatch_spacing = 0.2\n",
        )
        .unwrap();
        assert_eq!(s.read.dpi, 72.0);
        assert_eq!(s.read.tolerance_mm, 0.02);
        assert_eq!(s.read.limits.max_depth, 10);
        assert_eq!(s.group_by, GroupBy::Layer);
        assert_eq!(s.align, Align::Page);
        assert!(!s.two_opt);
        assert_eq!(s.join_tolerance_mm, 0.05);
        assert_eq!(s.machine.s_max, 255);
        assert_eq!(s.machine.laser_watts, 10.0);
        assert_eq!(s.machine.overscan_mm, 3.0);
        assert_eq!(s.machine.origin, (5.0, 0.0));
        assert_eq!(s.machine.bed_mm, Some((300.0, 200.0)));
        assert_eq!(s.defaults.speed_mm_min, 900.0);
        // the layer before [defaults] still inherits what the defaults say and overrides its own keys
        let red = s.params_for("#ff0000");
        assert_eq!(red.power_percent, 80.0);
        assert_eq!(red.speed_mm_min, 300.0);
        assert_eq!(red.passes, 2);
        assert_eq!(red.focus_step_mm, -0.5);
        assert_eq!(
            (red.kerf_mm, red.kerf_side, red.tabs, red.tab_width_mm),
            (0.2, KerfSide::Auto, 4, 1.5)
        );
        let marks = s.params_for("MARKS");
        assert_eq!(marks.mode, LayerMode::Engrave);
        assert_eq!(marks.power_percent, 30.0, "from the defaults");
        assert_eq!(marks.speed_mm_min, 900.0);
        assert_eq!((marks.hatch_angle_deg, marks.hatch_spacing_mm), (45.0, 0.2));
        // a layer the file does not name has the defaults
        assert_eq!(s.params_for("other"), s.defaults);
    }

    #[test]
    fn a_layer_with_no_key_is_named_with_the_defaults() {
        let s = parse("[layer Holes]\n").unwrap();
        assert_eq!(s.layers.len(), 1);
        assert_eq!(s.layers[0].0, "holes");
    }

    #[test]
    fn a_mistake_is_an_error_that_names_the_line() {
        for (text, needle) in [
            ("[machine]\ns_maxx = 1000\n", "line 2"),
            ("[machine]\ns_max = abc\n", "line 2"),
            ("[machine]\ns_max = 0\n", "s_max"),
            ("[defaults]\npower = 500\n", "power"),
            ("[defaults]\npower = 0\n", "power"),
            ("[defaults]\nspeed = 0\n", "speed"),
            ("[defaults]\npasses = 0\n", "passes"),
            ("[defaults]\npasses = 51\n", "passes"),
            ("[defaults]\nmode = burn\n", "line 2"),
            ("[defaults]\nkerf_side = left\n", "line 2"),
            ("[defaults]\nkerf = -1\n", "kerf"),
            ("[defaults]\nhatch_spacing = 0\n", "hatch_spacing"),
            ("[defaults]\nfocus_step = 5\npasses = 30\n", "focus"),
            ("[nothing]\n", "line 1"),
            ("[machine\n", "line 1"),
            ("[layer]\n", "line 1"),
            ("dpi = 96\n", "outside"),
            ("[read]\nthis is not a setting\n", "line 2"),
            ("[read]\ndpi = nan\n", "not a number"),
            ("[limits]\nmax_points = -4\n", "whole"),
            ("[limits]\nmax_depth = 0\n", "limit"),
            ("[read]\nalign = left\n", "line 2"),
            ("[order]\ntwo_opt = maybe\n", "line 2"),
        ] {
            let e = parse(text).map(|_| ()).expect_err(text);
            assert!(e.contains(needle), "{text:?} gave {e:?}");
        }
    }

    #[test]
    fn a_bed_needs_both_sizes_and_zero_means_none() {
        let s = parse("[machine]\nbed_x_mm = 100\nbed_y_mm = 0\n").unwrap_err();
        assert!(s.contains("bed"));
        let s = parse("[machine]\nbed_x_mm = 0\nbed_y_mm = 0\n").unwrap();
        assert_eq!(s.machine.bed_mm, None);
    }

    #[test]
    fn too_many_layers_are_refused() {
        let mut text = String::new();
        for i in 0..=MAX_LAYERS {
            text.push_str(&format!("[layer l{i}]\npower = 10\n"));
        }
        assert!(parse(&text).unwrap_err().contains("layers"));
    }

    #[test]
    fn a_skipped_layer_is_not_checked_for_its_numbers() {
        let s = parse("[layer a]\nmode = skip\npower = 999\n").unwrap();
        assert_eq!(s.params_for("a").mode, LayerMode::Skip);
    }

    #[test]
    fn the_words_of_the_choices_round_trip() {
        for m in [LayerMode::Cut, LayerMode::Engrave, LayerMode::Skip] {
            assert_eq!(LayerMode::from_word(m.word()), Some(m));
        }
        for k in [
            KerfSide::None,
            KerfSide::Auto,
            KerfSide::Inside,
            KerfSide::Outside,
        ] {
            assert_eq!(KerfSide::from_word(k.word()), Some(k));
        }
        assert_eq!(LayerMode::from_word(" CUT "), Some(LayerMode::Cut));
        assert_eq!(KerfSide::from_word("x"), None);
    }

    #[test]
    fn a_file_is_read_from_disk_with_a_limit_on_its_size() {
        let dir = std::env::temp_dir().join(format!("eh3d-laser-vconfig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let good = dir.join("a.cfg");
        std::fs::write(&good, "\u{feff}[machine]\ns_max = 500\n").unwrap();
        assert_eq!(load(&good).unwrap().machine.s_max, 500);
        let bad = dir.join("b.cfg");
        std::fs::write(&bad, "[machine]\ns_max = x\n").unwrap();
        let e = load(&bad).unwrap_err();
        assert!(e.contains("b.cfg") && e.contains("line 2"), "{e}");
        let big = dir.join("c.cfg");
        std::fs::write(&big, "#".repeat(MAX_CONFIG_BYTES as usize + 1)).unwrap();
        assert!(load(&big).unwrap_err().contains("larger"));
        assert!(load(&dir.join("missing.cfg")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nothing_in_a_damaged_file_panics() {
        let base = "[read]\ndpi = 96\n[layer #f00]\npower = 50\nmode = cut\n";
        for end in 0..=base.len() {
            let _ = parse(&base[..end]);
        }
        for junk in [
            "[",
            "]",
            "[]",
            "=",
            "[layer ]\n",
            "[layer x]\n=\n",
            "\u{0}\u{0}",
            "[defaults]\npower=1e999\n",
        ] {
            let _ = parse(junk);
        }
    }

    #[test]
    fn the_limit_of_power_is_full_power_unless_the_file_says_otherwise() {
        assert_eq!(Settings::default().machine.max_power_percent, 100.0);
        let s = parse("[machine]\nmax_power_percent = 30\n[defaults]\npower = 20\n").unwrap();
        assert_eq!(s.machine.max_power_percent, 30.0);
    }

    #[test]
    fn a_layer_over_the_limit_of_power_is_refused_and_names_the_layer() {
        let e = parse(
            "[machine]\nmax_power_percent = 30\n[defaults]\npower = 20\n[layer red]\npower = 31\n",
        )
        .unwrap_err();
        assert!(
            e.contains("layer red") && e.contains("max_power_percent"),
            "{e}"
        );
        // at the limit it is accepted, and a skipped layer is not checked
        parse("[machine]\nmax_power_percent = 30\n[defaults]\npower = 30\n").unwrap();
        parse(
            "[machine]\nmax_power_percent = 30\n[defaults]\npower = 20\n[layer a]\nmode = skip\npower = 90\n",
        )
        .unwrap();
    }

    #[test]
    fn the_defaults_over_the_limit_of_power_are_refused_too() {
        let e = parse("[machine]\nmax_power_percent = 30\n").unwrap_err();
        assert!(e.contains("[defaults]"), "{e}");
    }

    #[test]
    fn the_limit_of_power_has_a_range() {
        for bad in ["0", "0.05", "100.5", "-1", "x"] {
            let text = format!("[machine]\nmax_power_percent = {bad}\n[defaults]\npower = 0.1\n");
            assert!(parse(&text).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_frame_keeps_the_laser_off_by_default() {
        let f = Settings::default().frame;
        assert_eq!((f.feed_mm_min, f.laps, f.margin_mm), (3000.0, 1, 0.0));
        assert_eq!(f.pilot_percent, 0.0);
        let s =
            parse("[frame]\nfeed_mm_min = 1200\nlaps = 2\nmargin_mm = 1.5\npilot_percent = 2\n")
                .unwrap();
        assert_eq!(
            s.frame,
            FrameSettings {
                feed_mm_min: 1200.0,
                laps: 2,
                margin_mm: 1.5,
                pilot_percent: 2.0,
                max_pilot_percent: 5.0,
            }
        );
    }

    const TWO_MACHINES: &str = "[machine]\ns_max = 255\nbed_x_mm = 100\nbed_y_mm = 100\nprofile = Diode\n\
        [profile diode]\ntravel_x_mm = 400\ntravel_y_mm = 300\nmax_power_percent = 80\nmax_speed_mm_min = 6000\ns_max = 1000\nlaser_watts = 10\n\
        [profile CO2]\ns_max = 100\nmax_power_percent = 90\n";

    #[test]
    fn a_profile_is_the_machine_and_wins_over_the_machine_section() {
        let s = parse(TWO_MACHINES).unwrap();
        assert_eq!(s.profile.as_deref(), Some("diode"));
        assert_eq!(s.profiles.len(), 2);
        let m = s.machine;
        assert_eq!(m.s_max, 1000);
        assert_eq!(m.bed_mm, Some((400.0, 300.0)));
        assert_eq!((m.max_power_percent, m.max_speed_mm_min), (80.0, 6000.0));
        assert_eq!(m.laser_watts, 10.0);
        // what the file wrote in [machine] is kept apart
        assert_eq!(s.base_machine.s_max, 255);
        assert_eq!(s.base_machine.bed_mm, Some((100.0, 100.0)));
        assert_eq!(s.base_machine.max_power_percent, 100.0);
    }

    #[test]
    fn a_profile_chosen_later_is_applied_over_the_machine_and_not_over_the_first_profile() {
        let mut s = parse(TWO_MACHINES).unwrap();
        s.apply_profile(" co2 ").unwrap();
        assert_eq!(s.profile.as_deref(), Some("co2"));
        let m = s.machine;
        assert_eq!((m.s_max, m.max_power_percent), (100, 90.0));
        // the CO2 profile has no travel and no speed: the machine section decides, not the diode
        assert_eq!(m.bed_mm, Some((100.0, 100.0)));
        assert_eq!(m.max_speed_mm_min, 30_000.0);
        assert_eq!(m.laser_watts, 0.0);
        s.validate().unwrap();
    }

    #[test]
    fn a_profile_that_does_not_exist_is_an_error_that_lists_the_ones_there_are() {
        let mut s = parse(TWO_MACHINES).unwrap();
        let e = s.apply_profile("plasma").unwrap_err();
        assert!(e.contains("plasma") && e.contains("diode, co2"), "{e}");
        let e = parse("[machine]\nprofile = nothing\n").unwrap_err();
        assert!(e.contains("none"), "{e}");
        // the failed choice left the machine as it was
        assert_eq!(s.machine.s_max, 1000);
    }

    #[test]
    fn a_profile_with_a_wrong_value_is_refused_and_the_error_names_it() {
        for (text, word) in [
            ("[profile a]\ntravel_x_mm = 100\n", "travel"),
            (
                "[profile a]\ntravel_x_mm = 0\ntravel_y_mm = 100\n",
                "travel_x_mm",
            ),
            ("[profile a]\nmax_power_percent = 0\n", "max_power_percent"),
            (
                "[profile a]\nmax_power_percent = 101\n",
                "max_power_percent",
            ),
            ("[profile a]\nmax_speed_mm_min = 0\n", "max_speed_mm_min"),
            (
                "[profile a]\nmax_speed_mm_min = 30001\n",
                "max_speed_mm_min",
            ),
            ("[profile a]\ns_max = 0\n", "s_max"),
            ("[profile a]\ns_max = 100001\n", "s_max"),
            ("[profile a]\nlaser_watts = -1\n", "laser_watts"),
            ("[profile a]\nspeed = 5\n", "not a setting of a profile"),
        ] {
            let e = parse(text).unwrap_err();
            assert!(e.contains(word), "{text:?}: {e}");
        }
        // a profile section needs a name, and the sections of the file keep their own words
        assert!(parse("[profile]\ns_max = 5\n").is_err());
        // a key with no name of profile outside of a profile section is not a profile key
        assert!(parse("[machine]\ntravel_x_mm = 5\n").is_err());
    }

    #[test]
    fn a_profile_section_with_no_key_still_names_the_profile() {
        let s = parse("[profile empty]\n").unwrap();
        assert_eq!(s.profiles.len(), 1);
        assert_eq!(s.profiles[0].name, "empty");
        let mut s = s;
        s.apply_profile("empty").unwrap();
        assert_eq!(s.machine, Machine::default());
    }

    #[test]
    fn the_limits_of_the_profile_hold_over_the_layers_and_the_defaults() {
        // the power of a layer over the limit of the profile
        let e = parse("[machine]\nprofile = low\n[profile low]\nmax_power_percent = 30\n[defaults]\npower = 20\n[layer red]\npower = 40\n").unwrap_err();
        assert!(
            e.contains("layer red") && e.contains("max_power_percent"),
            "{e}"
        );
        // the speed of a layer over the limit of speed
        let e = parse("[machine]\nprofile = slow\n[profile slow]\nmax_speed_mm_min = 500\n[defaults]\nspeed = 100\n[layer red]\nspeed = 600\n").unwrap_err();
        assert!(
            e.contains("layer red") && e.contains("max_speed_mm_min"),
            "{e}"
        );
        // the same for [defaults], which has a speed of 600 unless it says another
        let e = parse("[machine]\nmax_speed_mm_min = 100\n").unwrap_err();
        assert!(
            e.contains("[defaults]") && e.contains("max_speed_mm_min"),
            "{e}"
        );
        parse("[machine]\nmax_speed_mm_min = 100\n[defaults]\nspeed = 100\n").unwrap();
        // a speed at the limit is allowed
        parse("[machine]\nmax_speed_mm_min = 900\n[defaults]\nspeed = 100\n[layer red]\nspeed = 900\n").unwrap();
    }

    #[test]
    fn the_trace_settings_are_read_and_the_defaults_are_the_ones_of_the_example() {
        assert_eq!(Settings::default().trace, TraceSettings::default());
        let s = parse(
            "[trace]\nthreshold = 90\ninvert = on\nsimplify_mm = 0.1\nmin_area_mm2 = 1\nmax_pixels = 1000\nmax_contours = 10\nmax_segments = 5000\n",
        )
        .unwrap();
        assert_eq!(
            s.trace,
            TraceSettings {
                threshold: 90,
                invert: true,
                simplify_mm: 0.1,
                min_area_mm2: 1.0,
                max_pixels: 1000,
                max_contours: 10,
                max_segments: 5000,
            }
        );
    }

    #[test]
    fn the_tone_settings_are_read_and_checked() {
        assert!(Settings::default().tone.is_identity());
        let s = parse(
            "[tone]\ngamma = 1.4\ncontrast = 10\nbrightness = -5\ninvert = on\nauto_level = yes\n",
        )
        .unwrap();
        assert_eq!(
            s.tone,
            Tone {
                brightness: -5.0,
                contrast: 10.0,
                gamma: 1.4,
                invert: true,
                auto_level: true,
            }
        );
        for text in [
            "[tone]\ngamma = 0\n",
            "[tone]\ngamma = 10.5\n",
            "[tone]\ncontrast = 101\n",
            "[tone]\nbrightness = -101\n",
            "[tone]\ninvert = maybe\n",
            "[tone]\nspeed = 5\n",
        ] {
            assert!(parse(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn a_trace_setting_out_of_range_is_refused() {
        for text in [
            "[trace]\nthreshold = 256\n",
            "[trace]\nthreshold = -1\n",
            "[trace]\nthreshold = 1.5\n",
            "[trace]\ninvert = maybe\n",
            "[trace]\nsimplify_mm = -0.1\n",
            "[trace]\nsimplify_mm = 5.1\n",
            "[trace]\nmin_area_mm2 = -1\n",
            "[trace]\nmax_pixels = 0\n",
            "[trace]\nmax_pixels = 25000001\n",
            "[trace]\nmax_contours = 0\n",
            "[trace]\nmax_segments = 50000001\n",
            "[trace]\nspeed = 5\n",
        ] {
            assert!(parse(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn a_frame_setting_out_of_range_is_refused() {
        for text in [
            "[frame]\nfeed_mm_min = 0\n",
            "[frame]\nfeed_mm_min = 30001\n",
            "[frame]\nlaps = 0\n",
            "[frame]\nlaps = 21\n",
            "[frame]\nmargin_mm = -1\n",
            "[frame]\nmargin_mm = 101\n",
            "[frame]\npilot_percent = 5.1\n",
            "[frame]\nmax_pilot_percent = 101\n",
            "[frame]\nmax_pilot_percent = -1\n",
            "[frame]\npilot_percent = 3\nmax_pilot_percent = 2\n",
            "[frame]\npilot_percent = -1\n",
            "[frame]\nlaps = 1.5\n",
            "[frame]\nspeed = 5\n",
        ] {
            assert!(parse(text).is_err(), "{text:?}");
        }
        // the pilot power obeys the limit of power of the machine
        let e = parse(
            "[machine]\nmax_power_percent = 2\n[defaults]\npower = 1\n[frame]\npilot_percent = 3\n",
        )
        .unwrap_err();
        assert!(e.contains("pilot_percent"), "{e}");
    }

    #[test]
    fn the_focus_test_needs_a_step_that_the_person_gives() {
        let f = Settings::default().focus;
        assert_eq!(f.z_step_mm, 0.0, "which way is down depends on the machine");
        assert_eq!((f.steps, f.length_mm, f.spacing_mm), (9, 10.0, 2.0));
        let s = parse(
            "[focus]\nz_start_mm = 1\nz_step_mm = -0.5\nsteps = 5\nlength_mm = 8\nspacing_mm = 3\nfeed_mm_min = 800\npower_percent = 20\n",
        )
        .unwrap();
        assert_eq!(
            s.focus,
            FocusSettings {
                z_start_mm: 1.0,
                z_step_mm: -0.5,
                steps: 5,
                length_mm: 8.0,
                spacing_mm: 3.0,
                feed_mm_min: 800.0,
                power_percent: 20.0
            }
        );
    }

    #[test]
    fn a_focus_setting_out_of_range_is_refused() {
        for text in [
            "[focus]\nz_start_mm = 101\n",
            "[focus]\nz_step_mm = 21\n",
            "[focus]\nz_step_mm = 6\nsteps = 30\n",
            "[focus]\nsteps = 1\n",
            "[focus]\nsteps = 31\n",
            "[focus]\nlength_mm = 0.5\n",
            "[focus]\nspacing_mm = 21\n",
            "[focus]\nfeed_mm_min = 0\n",
            "[focus]\npower_percent = 0\n",
            "[focus]\npower_percent = 101\n",
            "[focus]\nz = 1\n",
        ] {
            assert!(parse(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn the_overscan_that_verify_allows_is_read_and_the_default_is_none() {
        assert_eq!(Settings::default().verify, VerifySettings::default());
        assert_eq!(VerifySettings::default().overscan_mm, 0.0);
        let s = parse("[verify]\noverscan_mm = 3.5\n").unwrap();
        assert_eq!(s.verify.overscan_mm, 3.5);
        for text in [
            "[verify]\noverscan_mm = -1\n",
            "[verify]\noverscan_mm = 100.5\n",
            "[verify]\noverscan_mm = x\n",
            "[verify]\nspeed = 5\n",
        ] {
            assert!(parse(text).is_err(), "{text:?}");
        }
        assert!(parse("[verify]\noverscan_mm = 100\n").is_ok());
    }

    #[test]
    fn the_qr_settings_are_read_checked_and_the_defaults_are_the_ones_of_the_example() {
        assert_eq!(Settings::default().qr, QrSettings::default());
        let s = parse(
            "[qr]\nmodule_mm = 0.8\nline_mm = 0.2\npower_percent = 35\nspeed_mm_min = 1500\npasses = 2\nmax_bytes = 30\nmax_version = 3\necc = q\nmax_size_mm = 40\nmax_lines = 5000\n",
        )
        .unwrap();
        assert_eq!(
            s.qr,
            QrSettings {
                module_mm: 0.8,
                line_mm: 0.2,
                power_percent: 35.0,
                speed_mm_min: 1500.0,
                passes: 2,
                max_bytes: 30,
                max_version: 3,
                ecc: QrEcc::Q,
                max_size_mm: 40.0,
                max_lines: 5000,
                invert: false,
                overscan_mm: 0.0,
                mirror: false,
                max_minutes: 240.0,
                border_modules: 0,
            }
        );
        assert_eq!(
            parse("[qr]\nborder_modules = 8\n")
                .unwrap()
                .qr
                .border_modules,
            8
        );
        for bad in ["9", "-1", "1.5", "x"] {
            assert!(
                parse(&format!("[qr]\nborder_modules = {bad}\n")).is_err(),
                "{bad}"
            );
        }
        assert_eq!(
            parse("[qr]\nmax_minutes = 30\n").unwrap().qr.max_minutes,
            30.0
        );
        for bad in ["0.5", "1441", "x", "-3"] {
            assert!(
                parse(&format!("[qr]\nmax_minutes = {bad}\n")).is_err(),
                "{bad}"
            );
        }
        assert!(parse("[qr]\nmirror = on\n").unwrap().qr.mirror);
        assert!(!parse("[qr]\nmirror = off\n").unwrap().qr.mirror);
        assert!(parse("[qr]\nmirror = sideways\n").is_err());
        assert_eq!(
            parse("[qr]\noverscan_mm = 2.5\n").unwrap().qr.overscan_mm,
            2.5
        );
        assert!(parse("[qr]\noverscan_mm = 20\n").is_ok());
        assert!(parse("[qr]\noverscan_mm = -1\n").is_err());
        assert!(parse("[qr]\noverscan_mm = 20.5\n").is_err());
        assert!(parse("[qr]\noverscan_mm = x\n").is_err());
        assert!(parse("[qr]\ninvert = on\n").unwrap().qr.invert);
        assert!(!parse("[qr]\ninvert = off\n").unwrap().qr.invert);
        assert!(parse("[qr]\ninvert = maybe\n").is_err());
        for text in [
            "[qr]\nmodule_mm = 0.1\n",
            "[qr]\nmodule_mm = 11\n",
            "[qr]\nline_mm = 0.01\n",
            "[qr]\nline_mm = 1.5\n",
            "[qr]\nmodule_mm = 0.5\nline_mm = 0.6\n",
            "[qr]\npower_percent = 0\n",
            "[qr]\npower_percent = 100.5\n",
            "[qr]\nspeed_mm_min = 0\n",
            "[qr]\npasses = 0\n",
            "[qr]\npasses = 21\n",
            "[qr]\nmax_bytes = 0\n",
            "[qr]\nmax_bytes = 79\n",
            "[qr]\nmax_version = 0\n",
            "[qr]\nmax_version = 5\n",
            "[qr]\necc = x\n",
            "[qr]\nmax_size_mm = 0.5\n",
            "[qr]\nmax_size_mm = 1001\n",
            "[qr]\nmax_lines = 0\n",
            "[qr]\nmax_lines = 1000001\n",
            "[qr]\ncolour = red\n",
        ] {
            assert!(parse(text).is_err(), "{text:?}");
        }
        for (word, ecc) in [
            ("L", QrEcc::L),
            (" m ", QrEcc::M),
            ("q", QrEcc::Q),
            ("H", QrEcc::H),
        ] {
            assert_eq!(QrEcc::from_word(word), Some(ecc));
            assert_eq!(QrEcc::from_word(ecc.word()), Some(ecc));
        }
        assert_eq!(QrEcc::from_word(""), None);
        let example = load(std::path::Path::new(&format!(
            "{}/examples/plate.cfg",
            env!("CARGO_MANIFEST_DIR")
        )))
        .unwrap();
        assert_eq!(example.qr, QrSettings::default());
    }

    #[test]
    fn the_marks_settings_are_read_checked_and_the_defaults_are_the_ones_of_the_example() {
        assert_eq!(Settings::default().marks, MarksSettings::default());
        let s = parse(
            "[marks]\narm_mm = 8\nmargin_mm = 2.5\npower_percent = 12\nspeed_mm_min = 1500\npasses = 2\ncentre_cross = on\n",
        )
        .unwrap();
        assert_eq!(
            s.marks,
            MarksSettings {
                arm_mm: 8.0,
                margin_mm: 2.5,
                power_percent: 12.0,
                speed_mm_min: 1500.0,
                passes: 2,
                centre_cross: true,
            }
        );
        for bad in [
            "arm_mm = 0.5",
            "arm_mm = 101",
            "margin_mm = -1",
            "margin_mm = 51",
            "power_percent = 0",
            "power_percent = 101",
            "speed_mm_min = 0",
            "passes = 0",
            "passes = 21",
            "centre_cross = maybe",
            "passes = 1.5",
            "arm_mm = x",
        ] {
            assert!(parse(&format!("[marks]\n{bad}\n")).is_err(), "{bad}");
        }
        let example = load(std::path::Path::new(&format!(
            "{}/examples/plate.cfg",
            env!("CARGO_MANIFEST_DIR")
        )))
        .unwrap();
        assert_eq!(example.marks, MarksSettings::default());
    }

    #[test]
    fn the_server_settings_are_read_checked_and_the_token_never_shows() {
        assert_eq!(Settings::default().server, ServerSettings::default());
        assert!(!ServerSettings::default().is_configured());
        let s = parse(
            "[server]\nserver_address = 10.20.30.40:18200\nserver_token = abc123\nserver_machine = laser-1\nserver_timeout_s = 30\nserver_retries = 4\nserver_mdns = on\n",
        )
        .unwrap();
        assert_eq!(
            s.server,
            ServerSettings {
                server_address: "10.20.30.40:18200".to_string(),
                server_token: "abc123".to_string(),
                server_machine: "laser-1".to_string(),
                server_timeout_s: 30,
                server_retries: 4,
                server_mdns: true,
                ..ServerSettings::default()
            }
        );
        assert!(s.server.is_configured());
        // the key of the station and the keys of the secure link
        let pin = "AB:".repeat(31) + "AB";
        let keyed = parse(&format!(
            "[server]\nserver_station_key = eh3dst_bench\nserver_plain_any_host = on\nserver_tls_pin = {pin}\nserver_tls_pinning = off\n"
        ))
        .unwrap();
        assert_eq!(keyed.server.server_station_key, "eh3dst_bench");
        assert!(keyed.server.server_plain_any_host && !keyed.server.server_tls_pinning);
        assert_eq!(keyed.server.server_tls_pin, "ab".repeat(32));
        assert!(!format!("{:?}", keyed.server).contains("eh3dst_bench"));
        for bad in [
            "server_station_key = no-station",
            "server_tls_pin = 1234",
            "server_tls_pinning = maybe",
        ] {
            assert!(parse(&format!("[server]\n{bad}\n")).is_err(), "{bad}");
        }
        for shown in [format!("{:?}", s.server), format!("{s:?}")] {
            assert!(!shown.contains("abc123"), "{shown}");
            assert!(shown.contains("***"), "{shown}");
        }
        assert!(format!("{:?}", ServerSettings::default()).contains("server_token: \"\""));
        for bad in [
            "server_address = a b",
            "server_token = a b",
            "server_machine = a/b",
            "server_machine = ../x",
            "server_machine = a.b",
            "server_timeout_s = 0",
            "server_timeout_s = 121",
            "server_timeout_s = 1.5",
            "server_retries = 6",
            "server_retries = -1",
            "server_mdns = maybe",
            "server_port = 5",
        ] {
            assert!(parse(&format!("[server]\n{bad}\n")).is_err(), "{bad}");
        }
        // a comment after a value is not part of it, and the keys of other sections are not accepted here
        assert!(parse("[machine]\nserver_address = x\n").is_err());
        let example = load(std::path::Path::new(&format!(
            "{}/examples/plate.cfg",
            env!("CARGO_MANIFEST_DIR")
        )))
        .unwrap();
        assert_eq!(example.server, ServerSettings::default());
    }

    #[test]
    fn the_barcode_settings_are_read_checked_and_the_defaults_are_the_ones_of_the_example() {
        assert_eq!(Settings::default().barcode, BarcodeSettings::default());
        let s = parse(
            "[barcode]\nmodule_mm = 0.5\nheight_mm = 12\nline_mm = 0.25\npower_percent = 35\nspeed_mm_min = 1500\npasses = 2\nmax_chars = 30\nmax_width_mm = 200\nmax_lines = 5000\nmax_minutes = 30\nmirror = on\n",
        )
        .unwrap();
        assert_eq!(
            s.barcode,
            BarcodeSettings {
                module_mm: 0.5,
                height_mm: 12.0,
                line_mm: 0.25,
                power_percent: 35.0,
                speed_mm_min: 1500.0,
                passes: 2,
                max_chars: 30,
                max_width_mm: 200.0,
                max_lines: 5000,
                max_minutes: 30.0,
                mirror: true,
            }
        );
        for bad in [
            "module_mm = 0.05",
            "module_mm = 5.1",
            "height_mm = 0.5",
            "height_mm = 101",
            "line_mm = 0.5",
            "power_percent = 0",
            "speed_mm_min = 0",
            "passes = 0",
            "passes = 21",
            "max_chars = 0",
            "max_chars = 81",
            "max_width_mm = 0.5",
            "max_lines = 1000001",
            "max_minutes = 0.5",
            "mirror = sideways",
            "max_chars = 1.5",
            "module_mm = x",
        ] {
            assert!(parse(&format!("[barcode]\n{bad}\n")).is_err(), "{bad}");
        }
        let example = load(std::path::Path::new(&format!(
            "{}/examples/plate.cfg",
            env!("CARGO_MANIFEST_DIR")
        )))
        .unwrap();
        assert_eq!(example.barcode, BarcodeSettings::default());
    }

    #[test]
    fn the_text_settings_are_read_checked_and_the_defaults_are_the_ones_of_the_example() {
        assert_eq!(Settings::default().text, TextSettings::default());
        let s = parse(
            "[text]\nheight_mm = 12.5\nmax_height_mm = 40\nspacing_percent = 10\nline_spacing_percent = 80\npower_percent = 35\nspeed_mm_min = 1500\npasses = 2\nmax_chars = 50\n",
        )
        .unwrap();
        assert_eq!(
            s.text,
            TextSettings {
                height_mm: 12.5,
                max_height_mm: 40.0,
                spacing_percent: 10.0,
                line_spacing_percent: 80.0,
                power_percent: 35.0,
                speed_mm_min: 1500.0,
                passes: 2,
                max_chars: 50,
                mirror: false,
                align: TextAlign::Left,
                max_minutes: 240.0,
            }
        );
        assert_eq!(
            parse("[text]\nmax_minutes = 1440\n")
                .unwrap()
                .text
                .max_minutes,
            1440.0
        );
        for bad in ["0.5", "1441", "x", "-3"] {
            assert!(
                parse(&format!("[text]\nmax_minutes = {bad}\n")).is_err(),
                "{bad}"
            );
        }
        for (word, align) in [
            ("left", TextAlign::Left),
            (" Center ", TextAlign::Centre),
            ("centre", TextAlign::Centre),
            ("RIGHT", TextAlign::Right),
        ] {
            let s = parse(&format!("[text]\nalign = {word}\n")).unwrap();
            assert_eq!(s.text.align, align, "{word}");
            assert_eq!(TextAlign::from_word(align.word()), Some(align));
        }
        assert!(parse("[text]\nalign = middle\n").is_err());
        assert_eq!(TextAlign::from_word(""), None);
        assert!(parse("[text]\nmirror = on\n").unwrap().text.mirror);
        assert!(!parse("[text]\nmirror = off\n").unwrap().text.mirror);
        assert!(parse("[text]\nmirror = sideways\n").is_err());
        for text in [
            "[text]\nheight_mm = 0.5\n",
            "[text]\nheight_mm = 101\n",
            "[text]\nmax_height_mm = 1001\n",
            "[text]\nspacing_percent = -1\n",
            "[text]\nline_spacing_percent = 301\n",
            "[text]\npower_percent = 0\n",
            "[text]\npower_percent = 100.5\n",
            "[text]\nspeed_mm_min = 0\n",
            "[text]\npasses = 0\n",
            "[text]\npasses = 21\n",
            "[text]\nmax_chars = 0\n",
            "[text]\nmax_chars = 5001\n",
            "[text]\ncolour = red\n",
        ] {
            assert!(parse(text).is_err(), "{text:?}");
        }
        // the example file says the same as the defaults, for every section that has keys of this kind
        let example = load(std::path::Path::new(&format!(
            "{}/examples/plate.cfg",
            env!("CARGO_MANIFEST_DIR")
        )))
        .unwrap();
        assert_eq!(example.text, TextSettings::default());
        assert_eq!(example.calibrate, CalibrateSettings::default());
        assert_eq!(example.verify, VerifySettings::default());
    }

    #[test]
    fn the_calibrate_settings_are_read_and_the_defaults_are_the_ones_of_the_example() {
        assert_eq!(Settings::default().calibrate, CalibrateSettings::default());
        assert!(CalibrateSettings::default().labels);
        let s = parse(
            "[calibrate]\nsteps = 7\nspread_percent = 25.5\nlabels = off\nlabel_mm = 4\nmin_power_percent = 2.5\nmin_feed_mm_min = 50\n",
        )
        .unwrap();
        assert_eq!(
            s.calibrate,
            CalibrateSettings {
                steps: 7,
                spread_percent: 25.5,
                labels: false,
                label_mm: 4.0,
                min_power_percent: 2.5,
                min_feed_mm_min: 50.0,
            }
        );
        for text in [
            "[calibrate]\nsteps = 0\n",
            "[calibrate]\nsteps = 13\n",
            "[calibrate]\nsteps = 2.5\n",
            "[calibrate]\nspread_percent = -1\n",
            "[calibrate]\nspread_percent = 90.1\n",
            "[calibrate]\nlabels = maybe\n",
            "[calibrate]\nlabel_mm = 0.9\n",
            "[calibrate]\nlabel_mm = 20.1\n",
            "[calibrate]\nmin_power_percent = 0\n",
            "[calibrate]\nmin_power_percent = 101\n",
            "[calibrate]\nmin_feed_mm_min = 0\n",
            "[calibrate]\nmin_feed_mm_min = 30001\n",
            "[calibrate]\nspeed = 5\n",
        ] {
            assert!(parse(text).is_err(), "{text:?}");
        }
    }
}
