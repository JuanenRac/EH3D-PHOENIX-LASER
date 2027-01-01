// =============================================================================
// EH3D-PHOENIX-LASER - src/window.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The state of the window without a screen: the picture that is open, the settings, the engraving (or the calibration grid) that is worked out, the passes of the laser to draw, the
//! file to write and the status line. The window (`gui`) only draws this and passes on what the person does, so everything that can be decided is decided here, in code that is tested.
//! The engraving is made with the same functions as the command line (`dither`, `engrave`, `grid`) and written with the same header.

use crate::barcode;
use crate::calibrate::{self, focus_grid, focus_test, grid, labelled_grid, ladder, Grid, Labels};
use crate::commonmat;
use crate::cut::{layers as layer_list, plan as plan_cut};
use crate::dither::{dither, Method};
use crate::dxf::read_dxf;
use crate::frame::{self, Frame};
use crate::gcode_out::{header, sha256_hex, Header};
use crate::image::Gray;
use crate::lang::{fill, Lang, Msg};
use crate::lasermode::LaserMode;
use crate::lbrn2::{read_lbrn2, read_project};
use crate::linkpane::LoginStore;
use crate::materials::{self, Library, Material};
use crate::preview;
use crate::qr;
use crate::raster::{engrave_cells, overscan_for, Cells, Params, Sweep};
use crate::safety;
use crate::server;
use crate::suitetext::{Said, S};
use crate::suitewin::{Step, SuiteState};
use crate::svg::read_svg;
use crate::text;
use crate::tone::Tone;
use crate::trace;
use crate::vconfig::{
    self, BarcodeSettings, CalibrateSettings, FocusSettings, FrameSettings, KerfSide, LayerMode,
    LayerParams, MarksSettings, PreviewTheme, QrEcc, QrSettings, Settings, TextAlign, TextSettings,
    TraceSettings,
};
use crate::vector::{Drawing, ReadOptions};
use crate::verify;
use crate::viewport::Viewport;
use crate::wincamera::CameraPane;
use crate::winjournal::JournalPane;
use crate::winlive::LivePane;
use crate::winnest::NestPane;
use crate::winobjects::ObjectsPane;
use crate::winpresets::PresetsPane;
use crate::winshop::{Shop, TestsPane};
use crate::winwords::Word;
use std::path::{Path, PathBuf};

/// The largest file the window reads.
pub const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;

/// The most passes (pieces of the path of the head) that are kept to be drawn.
pub const MAX_SEGMENTS: usize = 300_000;

/// What a file chosen in the window is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// A picture (PNG, PGM) or a drawing (SVG, DXF).
    OpenImage,
    /// A settings file for the vector work.
    OpenConfig,
    ExportGcode,
    /// A library of materials.
    OpenMaterials,
    /// A G-code program (this program's or another's) to see, count and check.
    OpenGcode,
    /// A new, empty library of materials (the name is typed; a file that is there is never written over).
    NewMaterials,
    /// A saved answer of the controller to `$$`.
    OpenController,
    /// Another library of materials to bring into the one that is open.
    MergeMaterials,
    /// A project file of the suite to open.
    SuiteOpen,
    /// The name of a project file of the suite to save into.
    SuiteSaveAs,
    /// A file of objects to read.
    OpenObjects,
    /// The name of the file of objects to write.
    SaveObjects,
    /// A drawing to import into the project, keeping the original.
    SuiteImport,
    /// The folder a branch of the project is written into.
    SuiteExtract,
}

impl Job {
    pub fn is_export(self) -> bool {
        matches!(
            self,
            Job::ExportGcode
                | Job::NewMaterials
                | Job::SaveObjects
                | Job::SuiteSaveAs
                | Job::SuiteExtract
        )
    }

    /// The title of the jobs of the project of the suite (the others have theirs in [`Job::title`]).
    pub fn suite_title(self) -> Option<S> {
        match self {
            Job::SuiteOpen => Some(S::MenuOpen),
            Job::SuiteSaveAs => Some(S::MenuSaveAs),
            Job::SuiteImport => Some(S::MenuImport),
            Job::SuiteExtract => Some(S::MenuExtract),
            _ => None,
        }
    }

    /// The extensions the list of files shows.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Job::OpenImage => &[
                "png", "pgm", "pbm", "ppm", "pam", "pnm", "bmp", "gif", "jpg", "jpeg", "tif",
                "tiff", "tga", "qoi", "svg", "dxf", "plt", "hpgl", "lbrn2", "lbrn",
            ],
            Job::OpenConfig | Job::OpenObjects | Job::SaveObjects => &["cfg"],
            Job::ExportGcode => &["nc", "ngc", "gcode", "gc", "tap", "txt"],
            Job::OpenMaterials => &["cfg"],
            Job::OpenGcode => &["nc", "ngc", "gcode", "gc", "tap", "txt"],
            Job::NewMaterials => &["cfg"],
            Job::OpenController => &["txt", "log", "cfg"],
            Job::MergeMaterials => &["cfg"],
            Job::SuiteOpen | Job::SuiteSaveAs => &["eh3d"],
            Job::SuiteImport => &["svg", "dxf", "plt", "hpgl", "lbrn2", "lbrn"],
            Job::SuiteExtract => &[],
        }
    }

    pub fn title(self) -> Msg {
        match self {
            Job::OpenImage => Msg::TitleOpenImage,
            Job::OpenConfig => Msg::TitleOpenSettings,
            Job::ExportGcode => Msg::TitleExport,
            Job::OpenMaterials => Msg::TitleOpenMaterials,
            Job::OpenGcode => Msg::TitleOpenGcode,
            Job::NewMaterials => Msg::TitleNewMaterials,
            Job::OpenController => Msg::TitleOpenController,
            Job::MergeMaterials => Msg::TitleMergeMaterials,
            Job::OpenObjects => Msg::ObjectsLoad,
            Job::SaveObjects => Msg::ObjectsSave,
            Job::SuiteOpen | Job::SuiteImport => Msg::TitleOpenImage,
            Job::SuiteSaveAs | Job::SuiteExtract => Msg::TitleExport,
        }
    }
}

/// What the program makes: the engraving of a picture, the grid that finds the power and the feed that suit a material, or the cutting and engraving of a vector drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Engrave,
    Calibrate,
    Cut,
    /// The focus test: short lines side by side, each burnt with the head at another height.
    Focus,
    /// The frame of the work: the rectangle that holds it, traced with the laser off (or, only when the person confirms it, with a weak pilot power).
    Frame,
    /// A G-code program that was opened to see: its path, its time and what looks dangerous. It is never written again.
    Preview,
    /// The outline of the picture that is open (a logo, a silhouette, a stencil), cut or filled with lines like the shapes of a drawing.
    Trace,
    /// A line of text, or several, burnt with the font of strokes of the program.
    Text,
    /// Some data burnt as a QR code, filling its dark modules.
    Qr,
    /// The positioning marks: an L at each corner of a rectangle of a size that is typed, burnt at a low power.
    Marks,
    /// Some data burnt as a Code 128 barcode, filling its bars.
    Barcode,
}

/// How a grey picture becomes dots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    FloydSteinberg,
    Atkinson,
    Bayer,
    Threshold,
    Jarvis,
    Stucki,
    Sierra,
    Burkes,
    Halftone,
    Newsprint,
}

impl Kind {
    pub const ALL: [Kind; 10] = [
        Kind::FloydSteinberg,
        Kind::Atkinson,
        Kind::Bayer,
        Kind::Threshold,
        Kind::Jarvis,
        Kind::Stucki,
        Kind::Sierra,
        Kind::Burkes,
        Kind::Halftone,
        Kind::Newsprint,
    ];

    /// The kind of dots a word of a material or of the command line names.
    pub fn from_word(word: &str) -> Option<Kind> {
        match word.trim().to_ascii_lowercase().as_str() {
            "fs" | "floyd-steinberg" => Some(Kind::FloydSteinberg),
            "atkinson" => Some(Kind::Atkinson),
            "bayer" | "ordered" => Some(Kind::Bayer),
            "threshold" => Some(Kind::Threshold),
            "jarvis" => Some(Kind::Jarvis),
            "stucki" => Some(Kind::Stucki),
            "sierra" => Some(Kind::Sierra),
            "burkes" => Some(Kind::Burkes),
            "halftone" => Some(Kind::Halftone),
            "newsprint" => Some(Kind::Newsprint),
            _ => None,
        }
    }

    /// The word a library of materials writes for it.
    pub fn word(self) -> &'static str {
        match self {
            Kind::FloydSteinberg => "fs",
            Kind::Atkinson => "atkinson",
            Kind::Bayer => "bayer",
            Kind::Threshold => "threshold",
            Kind::Jarvis => "jarvis",
            Kind::Stucki => "stucki",
            Kind::Sierra => "sierra",
            Kind::Burkes => "burkes",
            Kind::Halftone => "halftone",
            Kind::Newsprint => "newsprint",
        }
    }

    pub fn label(self) -> Msg {
        match self {
            Kind::FloydSteinberg => Msg::DitherFs,
            Kind::Atkinson => Msg::DitherAtkinson,
            Kind::Bayer => Msg::DitherBayer,
            Kind::Threshold => Msg::DitherThreshold,
            Kind::Jarvis => Msg::DitherJarvis,
            Kind::Stucki => Msg::DitherStucki,
            Kind::Sierra => Msg::DitherSierra,
            Kind::Burkes => Msg::DitherBurkes,
            Kind::Halftone => Msg::DitherHalftone,
            Kind::Newsprint => Msg::DitherNewsprint,
        }
    }
}

/// A setting that is typed in a box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    WidthMm,
    DotMm,
    Threshold,
    Feed,
    Power,
    SMax,
    Overscan,
    Accel,
    OriginX,
    OriginY,
    Powers,
    Feeds,
    Dpi,
    Tolerance,
    Gamma,
    Contrast,
    Brightness,
    MinPower,
    ScanOffset,
    DotCorrection,
    MaxPower,
    MaxSpeed,
    ZStart,
    ZStep,
    FocusLines,
    FocusLength,
    FocusSpacing,
    FocusFeed,
    FocusPower,
    FrameMargin,
    FramePilot,
    FrameLaps,
    FrameFeed,
    TraceThreshold,
    TraceSimplify,
    TraceMinArea,
    CalSteps,
    CalSpread,
    CalLabelMm,
    CalMinPower,
    CalMinFeed,
    VerifyOverscan,
    TextHeight,
    TextMaxHeight,
    TextSpacing,
    TextLineSpacing,
    TextPower,
    TextSpeed,
    TextPasses,
    TextMaxChars,
    TextMaxMinutes,
    QrModule,
    QrLine,
    QrPower,
    QrSpeed,
    QrPasses,
    QrMaxBytes,
    QrMaxVersion,
    QrMaxSize,
    QrMaxLines,
    QrOverscan,
    QrMaxMinutes,
    QrBorder,
    LaserWatts,
    FocusPowers,
    MarksWidth,
    MarksHeight,
    MarksArm,
    MarksMargin,
    MarksPower,
    MarksSpeed,
    MarksPasses,
    BarcodeModule,
    BarcodeHeight,
    BarcodeLine,
    BarcodePower,
    BarcodeSpeed,
    BarcodePasses,
    BarcodeMaxChars,
    BarcodeMaxWidth,
    BarcodeMaxLines,
    BarcodeMaxMinutes,
}

/// The group of the side panel a setting belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Image,
    Laser,
    Calibration,
    Vector,
    Focus,
    Frame,
    Trace,
    Verify,
    Text,
    Qr,
    Marks,
    Barcode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub key: Key,
    pub label: Msg,
    pub section: Section,
    pub text: String,
}

fn default_fields() -> Vec<Field> {
    let f = |key, label, section, text: &str| Field {
        key,
        label,
        section,
        text: text.to_string(),
    };
    let d = TextSettings::default();
    let qd = QrSettings::default();
    let kd = MarksSettings::default();
    let bd = BarcodeSettings::default();
    let t = |v: f64| format!("{v}");
    vec![
        f(Key::WidthMm, Msg::WidthMm, Section::Image, "50"),
        f(Key::DotMm, Msg::DotMm, Section::Image, "0.1"),
        f(Key::Threshold, Msg::Threshold, Section::Image, "128"),
        f(Key::Gamma, Msg::Gamma, Section::Image, "1"),
        f(Key::Contrast, Msg::Contrast, Section::Image, "0"),
        f(Key::Brightness, Msg::Brightness, Section::Image, "0"),
        f(Key::MinPower, Msg::MinPower, Section::Image, "0"),
        f(Key::ScanOffset, Msg::ScanOffset, Section::Image, "0"),
        f(Key::DotCorrection, Msg::DotCorrection, Section::Image, "0"),
        f(Key::Feed, Msg::Feed, Section::Laser, "3000"),
        f(Key::Power, Msg::Power, Section::Laser, "50"),
        f(Key::SMax, Msg::SMax, Section::Laser, "1000"),
        f(Key::Overscan, Msg::Overscan, Section::Laser, "2"),
        f(Key::Accel, Msg::Accel, Section::Laser, "1000"),
        f(Key::OriginX, Msg::OriginX, Section::Laser, "0"),
        f(Key::OriginY, Msg::OriginY, Section::Laser, "0"),
        f(Key::MaxPower, Msg::MaxPower, Section::Laser, "100"),
        f(Key::MaxSpeed, Msg::MaxSpeed, Section::Laser, "30000"),
        f(Key::LaserWatts, Msg::LaserWatts, Section::Laser, "0"),
        f(
            Key::Powers,
            Msg::Powers,
            Section::Calibration,
            "20,40,60,80",
        ),
        f(
            Key::Feeds,
            Msg::Feeds,
            Section::Calibration,
            "1000,2000,3000",
        ),
        f(Key::Dpi, Msg::Dpi, Section::Vector, "96"),
        f(Key::Tolerance, Msg::Tolerance, Section::Vector, "0.01"),
        f(Key::ZStart, Msg::ZStart, Section::Focus, "0"),
        f(Key::ZStep, Msg::ZStep, Section::Focus, "0"),
        f(Key::FocusLines, Msg::FocusLines, Section::Focus, "9"),
        f(Key::FocusLength, Msg::FocusLength, Section::Focus, "10"),
        f(Key::FocusSpacing, Msg::FocusSpacing, Section::Focus, "2"),
        f(Key::FocusFeed, Msg::Feed, Section::Focus, "1000"),
        f(Key::FocusPower, Msg::Power, Section::Focus, "30"),
        f(Key::FocusPowers, Msg::FocusPowers, Section::Focus, ""),
        f(
            Key::BarcodeModule,
            Msg::BarcodeModuleMm,
            Section::Barcode,
            &t(bd.module_mm),
        ),
        f(
            Key::BarcodeHeight,
            Msg::BarcodeHeightMm,
            Section::Barcode,
            &t(bd.height_mm),
        ),
        f(
            Key::BarcodeLine,
            Msg::QrLineMm,
            Section::Barcode,
            &t(bd.line_mm),
        ),
        f(
            Key::BarcodePower,
            Msg::Power,
            Section::Barcode,
            &t(bd.power_percent),
        ),
        f(
            Key::BarcodeSpeed,
            Msg::Feed,
            Section::Barcode,
            &t(bd.speed_mm_min),
        ),
        f(
            Key::BarcodePasses,
            Msg::Passes,
            Section::Barcode,
            &bd.passes.to_string(),
        ),
        f(
            Key::BarcodeMaxChars,
            Msg::TextMaxChars,
            Section::Barcode,
            &bd.max_chars.to_string(),
        ),
        f(
            Key::BarcodeMaxWidth,
            Msg::BarcodeMaxWidth,
            Section::Barcode,
            &t(bd.max_width_mm),
        ),
        f(
            Key::BarcodeMaxLines,
            Msg::QrMaxLines,
            Section::Barcode,
            &bd.max_lines.to_string(),
        ),
        f(
            Key::BarcodeMaxMinutes,
            Msg::MaxMinutes,
            Section::Barcode,
            &t(bd.max_minutes),
        ),
        f(Key::MarksWidth, Msg::MarksWidth, Section::Marks, "50"),
        f(Key::MarksHeight, Msg::MarksHeight, Section::Marks, "50"),
        f(Key::MarksArm, Msg::MarksArm, Section::Marks, &t(kd.arm_mm)),
        f(
            Key::MarksMargin,
            Msg::Margin,
            Section::Marks,
            &t(kd.margin_mm),
        ),
        f(
            Key::MarksPower,
            Msg::Power,
            Section::Marks,
            &t(kd.power_percent),
        ),
        f(
            Key::MarksSpeed,
            Msg::Feed,
            Section::Marks,
            &t(kd.speed_mm_min),
        ),
        f(
            Key::MarksPasses,
            Msg::Passes,
            Section::Marks,
            &kd.passes.to_string(),
        ),
        f(Key::FrameMargin, Msg::Margin, Section::Frame, "0"),
        f(Key::FramePilot, Msg::PilotPower, Section::Frame, "0"),
        f(Key::FrameLaps, Msg::Laps, Section::Frame, "1"),
        f(Key::FrameFeed, Msg::FrameFeed, Section::Frame, "3000"),
        f(Key::TraceThreshold, Msg::Threshold, Section::Trace, "128"),
        f(
            Key::TraceSimplify,
            Msg::TraceSimplify,
            Section::Trace,
            "0.02",
        ),
        f(Key::TraceMinArea, Msg::TraceMinArea, Section::Trace, "0.05"),
        f(Key::CalSteps, Msg::CalSteps, Section::Calibration, "5"),
        f(Key::CalSpread, Msg::CalSpread, Section::Calibration, "40"),
        f(Key::CalLabelMm, Msg::CalLabelMm, Section::Calibration, "3"),
        f(
            Key::CalMinPower,
            Msg::CalMinPower,
            Section::Calibration,
            "1",
        ),
        f(Key::CalMinFeed, Msg::CalMinFeed, Section::Calibration, "10"),
        f(
            Key::VerifyOverscan,
            Msg::VerifyOverscan,
            Section::Verify,
            "0",
        ),
        f(
            Key::TextHeight,
            Msg::TextHeight,
            Section::Text,
            &t(d.height_mm),
        ),
        f(
            Key::TextMaxHeight,
            Msg::TextMaxHeight,
            Section::Text,
            &t(d.max_height_mm),
        ),
        f(
            Key::TextSpacing,
            Msg::TextSpacing,
            Section::Text,
            &t(d.spacing_percent),
        ),
        f(
            Key::TextLineSpacing,
            Msg::TextLineSpacing,
            Section::Text,
            &t(d.line_spacing_percent),
        ),
        f(
            Key::TextPower,
            Msg::Power,
            Section::Text,
            &t(d.power_percent),
        ),
        f(Key::TextSpeed, Msg::Feed, Section::Text, &t(d.speed_mm_min)),
        f(
            Key::TextPasses,
            Msg::Passes,
            Section::Text,
            &d.passes.to_string(),
        ),
        f(
            Key::TextMaxChars,
            Msg::TextMaxChars,
            Section::Text,
            &d.max_chars.to_string(),
        ),
        f(
            Key::TextMaxMinutes,
            Msg::MaxMinutes,
            Section::Text,
            &t(d.max_minutes),
        ),
        f(
            Key::QrModule,
            Msg::QrModuleMm,
            Section::Qr,
            &t(qd.module_mm),
        ),
        f(Key::QrLine, Msg::QrLineMm, Section::Qr, &t(qd.line_mm)),
        f(Key::QrPower, Msg::Power, Section::Qr, &t(qd.power_percent)),
        f(Key::QrSpeed, Msg::Feed, Section::Qr, &t(qd.speed_mm_min)),
        f(
            Key::QrPasses,
            Msg::Passes,
            Section::Qr,
            &qd.passes.to_string(),
        ),
        f(
            Key::QrMaxBytes,
            Msg::QrMaxBytes,
            Section::Qr,
            &qd.max_bytes.to_string(),
        ),
        f(
            Key::QrMaxVersion,
            Msg::QrMaxVersion,
            Section::Qr,
            &qd.max_version.to_string(),
        ),
        f(
            Key::QrMaxSize,
            Msg::QrMaxSize,
            Section::Qr,
            &t(qd.max_size_mm),
        ),
        f(
            Key::QrMaxLines,
            Msg::QrMaxLines,
            Section::Qr,
            &qd.max_lines.to_string(),
        ),
        f(
            Key::QrOverscan,
            Msg::Overscan,
            Section::Qr,
            &t(qd.overscan_mm),
        ),
        f(
            Key::QrMaxMinutes,
            Msg::MaxMinutes,
            Section::Qr,
            &t(qd.max_minutes),
        ),
        f(
            Key::QrBorder,
            Msg::QrBorder,
            Section::Qr,
            &qd.border_modules.to_string(),
        ),
    ]
}

/// A setting of a layer that is typed in a box of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerField {
    Power,
    Speed,
    Passes,
    Focus,
    Kerf,
    Tabs,
    TabWidth,
    HatchAngle,
    HatchSpacing,
    PerfCut,
    PerfGap,
}

impl LayerField {
    pub const ALL: [LayerField; 11] = [
        LayerField::Power,
        LayerField::Speed,
        LayerField::Passes,
        LayerField::Focus,
        LayerField::Kerf,
        LayerField::Tabs,
        LayerField::TabWidth,
        LayerField::HatchAngle,
        LayerField::HatchSpacing,
        LayerField::PerfCut,
        LayerField::PerfGap,
    ];

    pub fn label(self) -> Msg {
        match self {
            LayerField::Power => Msg::LayerPower,
            LayerField::Speed => Msg::LayerSpeed,
            LayerField::Passes => Msg::Passes,
            LayerField::Focus => Msg::FocusStep,
            LayerField::Kerf => Msg::Kerf,
            LayerField::Tabs => Msg::Tabs,
            LayerField::TabWidth => Msg::TabWidth,
            LayerField::HatchAngle => Msg::HatchAngle,
            LayerField::HatchSpacing => Msg::HatchSpacing,
            LayerField::PerfCut => Msg::PerfCut,
            LayerField::PerfGap => Msg::PerfGap,
        }
    }
}

/// A row of the table of layers: a layer or a colour of the drawing with what is done with it.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerRow {
    pub key: String,
    pub shapes: usize,
    pub mode: LayerMode,
    pub kerf_side: KerfSide,
    /// Whether the shapes that are engraved are filled a second time at right angles.
    pub hatch_cross: bool,
    /// Whether the layer asks for the air assist. The air word is written only when `air_command` of `[machine]` is M7 or M8.
    pub air: bool,
    /// The person ticked or cleared the air box of this row (or gave it a preset that did): the project keeps that choice.
    pub air_chosen: bool,
    /// The text of each box, in the order of [`LayerField::ALL`].
    pub fields: [String; 11],
}

impl LayerRow {
    pub(crate) fn new(key: &str, shapes: usize, p: &LayerParams) -> LayerRow {
        let t = |v: f64| format!("{v}");
        LayerRow {
            key: key.to_string(),
            shapes,
            mode: p.mode,
            kerf_side: p.kerf_side,
            hatch_cross: p.hatch_cross,
            air: p.air,
            air_chosen: false,
            fields: [
                t(p.power_percent),
                t(p.speed_mm_min),
                p.passes.to_string(),
                t(p.focus_step_mm),
                t(p.kerf_mm),
                p.tabs.to_string(),
                t(p.tab_width_mm),
                t(p.hatch_angle_deg),
                t(p.hatch_spacing_mm),
                t(p.perf_cut_mm),
                t(p.perf_gap_mm),
            ],
        }
    }
}

/// A straight pass of the head, seen from above.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seg {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    /// The laser is on.
    pub burn: bool,
    /// The power, from 0 to 1 of the full power.
    pub level: f64,
}

/// The moves of a program that was opened, in millimetres, as [`preview::read`] understands them, cut short at [`MAX_SEGMENTS`].
fn opened_segments(gcode: &str, smax: u32) -> (Vec<Seg>, bool) {
    let program = preview::read(gcode);
    let full = f64::from(smax.max(1));
    let segs: Vec<Seg> = program
        .moves
        .iter()
        .filter(|m| m.length() > 0.0)
        .take(MAX_SEGMENTS + 1)
        .map(|m| Seg {
            x0: m.from.0,
            y0: m.from.1,
            x1: m.to.0,
            y1: m.to.1,
            burn: m.power > 0.0,
            level: (m.power / full).clamp(0.0, 1.0),
        })
        .collect();
    let cut = segs.len() > MAX_SEGMENTS;
    (segs.into_iter().take(MAX_SEGMENTS).collect(), cut)
}

/// The passes of a G-code program of the laser, read from its text (the same text that is written), and whether the list was cut short at [`MAX_SEGMENTS`]. A move with `G1` is a
/// pass; it burns when the spindle value `S` is more than 0. `smax` is the value that is full power.
pub fn passes(gcode: &str, smax: u32) -> (Vec<Seg>, bool) {
    passes_of(gcode, smax, false)
}

/// The same, and with `rapid` also the moves with `G0` (the travel between the contours of a drawing) as passes with the laser off.
pub fn passes_of(gcode: &str, smax: u32, rapid: bool) -> (Vec<Seg>, bool) {
    let mut segs = Vec::new();
    let (mut x, mut y, mut s) = (0.0_f64, 0.0_f64, 0.0_f64);
    let mut line_mode = false;
    for raw in gcode.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('(') {
            continue;
        }
        let (mut nx, mut ny) = (x, y);
        let mut moved = false;
        for token in line.split_whitespace() {
            let mut chars = token.chars();
            let Some(letter) = chars.next() else {
                continue;
            };
            let Ok(v) = chars.as_str().parse::<f64>() else {
                continue;
            };
            if !v.is_finite() {
                continue;
            }
            match letter.to_ascii_uppercase() {
                'G' if v == 0.0 => line_mode = false,
                'G' if v == 1.0 => line_mode = true,
                'X' => {
                    nx = v;
                    moved = true;
                }
                'Y' => {
                    ny = v;
                    moved = true;
                }
                'S' => s = v,
                _ => {}
            }
        }
        if moved && (line_mode || rapid) && (nx - x).hypot(ny - y) > 0.0 {
            if segs.len() >= MAX_SEGMENTS {
                return (segs, true);
            }
            segs.push(Seg {
                x0: x,
                y0: y,
                x1: nx,
                y1: ny,
                burn: line_mode && s > 0.0,
                level: (s / f64::from(smax.max(1))).clamp(0.0, 1.0),
            });
        }
        x = nx;
        y = ny;
    }
    (segs, false)
}

/// The words that say what a program does: the moves, the burnt and travelled length and the time it takes.
fn preview_line(lang: Lang, moves: usize, burn_mm: f64, travel_mm: f64, seconds: f64) -> String {
    fill(
        Msg::PreviewLine.tr(lang),
        &[
            &moves.to_string(),
            &format!("{burn_mm:.0}"),
            &format!("{travel_mm:.0}"),
            &preview::clock(seconds),
        ],
    )
}

/// The colour of a burning pass between the lowest power (0) and the full power (1): dark red, red, orange, yellow.
pub fn fire(t: f64) -> [u8; 3] {
    const STOPS: [[f64; 3]; 4] = [
        [0.45, 0.05, 0.05],
        [0.95, 0.15, 0.10],
        [1.00, 0.60, 0.10],
        [1.00, 0.95, 0.55],
    ];
    let t = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pos = t * 3.0;
    let i = (pos.floor() as usize).min(2);
    let f = pos - i as f64;
    std::array::from_fn(|k| {
        let v = STOPS[i][k] + (STOPS[i + 1][k] - STOPS[i][k]) * f;
        (v * 255.0).round() as u8
    })
}

/// The colour of a burning pass in the theme of the preview. For orange goggles (450 nm), which take away blue and most of green, the power is told by how bright the red is.
pub fn burn_colour(theme: PreviewTheme, t: f64) -> [u8; 3] {
    match theme {
        PreviewTheme::Normal => fire(t),
        PreviewTheme::Goggles450 => {
            let t = if t.is_finite() {
                t.clamp(0.0, 1.0)
            } else {
                0.0
            };
            [
                (130.0 + 125.0 * t).round() as u8,
                (200.0 * t).round() as u8,
                0,
            ]
        }
    }
}

/// The colours of the travel, of the edge of the work and of a cut in the theme of the preview.
pub fn line_colours(theme: PreviewTheme) -> [[u8; 3]; 3] {
    match theme {
        PreviewTheme::Normal => [[0x4a, 0x55, 0x66], [0x4d, 0xd0, 0xe1], [0xff, 0x6a, 0x3d]],
        PreviewTheme::Goggles450 => [[0x60, 0x00, 0x00], [0xff, 0xff, 0x00], [0xff, 0x60, 0x00]],
    }
}

/// The bytes of a file, if it is not too big.
fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    let shown = path.display();
    crate::pathlist::check_read(path).map_err(|e| format!("{shown}: {e}"))?;
    let meta = std::fs::metadata(path).map_err(|e| format!("{shown}: {e}"))?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(format!("{shown}: the file is larger than the window reads"));
    }
    std::fs::read(path).map_err(|e| format!("{shown}: {e}"))
}

/// Written beside and renamed, so that a file is never left half written.
pub fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    write_atomic_bytes(path, text.as_bytes())
}

/// As `write_atomic`, for bytes that are not text (a picture).
pub fn write_atomic_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    crate::pathlist::check_write(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    let (tmp, mut file) = create_beside(path).map_err(fail)?;
    let written = std::io::Write::write_all(&mut file, bytes).and_then(|()| file.sync_all());
    drop(file);
    written
        .and_then(|()| std::fs::rename(&tmp, path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            fail(e)
        })
}

/// A new file beside `path` to write into before it takes its name; a file that is there already is left alone.
fn create_beside(path: &Path) -> std::io::Result<(PathBuf, std::fs::File)> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    loop {
        let tmp = PathBuf::from(format!(
            "{}.{}-{}.tmp",
            path.display(),
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
        {
            Ok(file) => return Ok((tmp, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
}

/// True when two paths name the same file (compared once resolved; by their text when one does not exist yet).
pub fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// The extension of a file in lower case ("" when it has none).
fn extension_of(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Whether a file is one the window opens when it is dropped on it (a settings file, a project, a drawing, a picture or a
/// G-code program): the panel of the attachments leaves those to the window.
pub fn opens_file(path: &Path) -> bool {
    matches!(
        extension_of(path).as_str(),
        "cfg"
            | "eh3d"
            | "svg"
            | "dxf"
            | "plt"
            | "hpgl"
            | "lbrn2"
            | "lbrn"
            | "png"
            | "pgm"
            | "pbm"
            | "ppm"
            | "pam"
            | "pnm"
            | "bmp"
            | "gif"
            | "jpg"
            | "jpeg"
            | "tif"
            | "tiff"
            | "tga"
            | "qoi"
            | "nc"
            | "ngc"
            | "gcode"
            | "gc"
            | "tap"
    )
}

/// The bytes of a file, if it is not larger than `max` bytes.
pub(crate) fn read_file_up_to(path: &Path, max: u64) -> Result<Vec<u8>, String> {
    let shown = path.display();
    crate::pathlist::check_read(path).map_err(|e| format!("{shown}: {e}"))?;
    let meta = std::fs::metadata(path).map_err(|e| format!("{shown}: {e}"))?;
    if meta.len() > max {
        return Err(format!(
            "{shown}: the file is larger than {max} bytes (max_file_bytes)"
        ));
    }
    std::fs::read(path).map_err(|e| format!("{shown}: {e}"))
}

/// Reads a drawing according to the extension of its file.
pub(crate) fn parse_drawing(
    bytes: &[u8],
    ext: &str,
    opts: &ReadOptions,
) -> Result<Drawing, String> {
    match ext {
        "svg" => read_svg(bytes, opts),
        "dxf" => read_dxf(bytes, opts),
        "lbrn2" | "lbrn" => read_lbrn2(bytes, opts),
        "plt" | "hpgl" => crate::hpgl::read_hpgl(bytes, opts),
        _ => Err("not a drawing this program reads (SVG, DXF, HP-GL, LBRN2)".to_string()),
    }
}

/// A drawing from its bytes, read by what the extension of its path says.
pub(crate) fn read_vector(
    path: &Path,
    bytes: Vec<u8>,
    opts: &ReadOptions,
) -> Result<VectorFile, Status> {
    let ext = extension_of(path);
    if bytes.len() > opts.limits.max_file_bytes {
        return Err(Status::Failed(format!(
            "{}: the file is larger than {} bytes (max_file_bytes)",
            path.display(),
            opts.limits.max_file_bytes
        )));
    }
    let failed = |e: String| Status::Failed(format!("{}: {e}", path.display()));
    let (drawing, hints) = if ext == "lbrn2" || ext == "lbrn" {
        let project = read_project(&bytes, opts).map_err(failed)?;
        let hints = project.hints();
        (project.drawing, hints)
    } else {
        (
            parse_drawing(&bytes, &ext, opts).map_err(failed)?,
            Vec::new(),
        )
    };
    Ok(VectorFile {
        path: path.to_path_buf(),
        name: name_of(path),
        ext,
        bytes,
        drawing,
        hints,
    })
}

pub(crate) fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The G-code program that is open to be seen.
#[derive(Debug, Clone)]
pub struct ProgramFile {
    pub path: PathBuf,
    pub name: String,
    pub text: String,
}

/// The picture that is open.
#[derive(Debug, Clone)]
pub struct Picture {
    pub path: PathBuf,
    pub name: String,
    pub bytes: Vec<u8>,
    pub gray: Gray,
}

/// The drawing that is open: the file as it was read (its bytes, for the hash of the header and to read it again when the dpi or the tolerance changes) and what it holds.
#[derive(Debug, Clone)]
pub struct VectorFile {
    pub path: PathBuf,
    pub name: String,
    /// `svg`, `dxf` or `lbrn2`.
    pub ext: String,
    pub bytes: Vec<u8>,
    pub drawing: Drawing,
    /// What a project file says for each of its layers (by the key of the layer): it fills the table of layers unless the settings file names the layer.
    pub hints: Vec<(String, LayerParams)>,
}

/// What was worked out, for the status line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Summary {
    Engraved {
        dots_w: usize,
        dots_h: usize,
        width_mm: f64,
        height_mm: f64,
        rows: usize,
        runs: usize,
        burn_mm: f64,
        seconds: f64,
    },
    Calibrated {
        squares: usize,
    },
    Focused {
        lines: u32,
        length_mm: f64,
    },
    /// The focus grid: the lines of the focus test once for each power.
    FocusGrid {
        rows: u32,
        powers: usize,
        length_mm: f64,
    },
    /// A program that was opened to be seen.
    Previewed {
        moves: usize,
        burn_mm: f64,
        travel_mm: f64,
        seconds: f64,
    },
    /// The rectangle of the work; `pilot_percent` is 0 when the laser stays off.
    Framed {
        width_mm: f64,
        height_mm: f64,
        laps: u32,
        pilot_percent: f64,
    },
    Cut {
        layers: usize,
        paths: usize,
        cut_mm: f64,
        engrave_mm: f64,
        travel_mm: f64,
        seconds: f64,
    },
    /// The outline of a picture, cut or engraved.
    Traced {
        contours: usize,
        points: usize,
        cut_mm: f64,
        engrave_mm: f64,
        seconds: f64,
    },
    /// A text burnt with the font of strokes.
    Texted {
        chars: usize,
        width_mm: f64,
        height_mm: f64,
        strokes: usize,
    },
    /// A Code 128 barcode burnt by filling its bars.
    BarcodeMade {
        chars: usize,
        set: char,
        width_mm: f64,
        height_mm: f64,
    },
    /// The positioning marks of a rectangle.
    MarksMade {
        width_mm: f64,
        height_mm: f64,
        arm_mm: f64,
        strokes: usize,
    },
    /// A QR code burnt by filling its modules.
    QrMade {
        bytes: usize,
        version: u32,
        modules: usize,
        side_mm: f64,
    },
}

/// The G-code that was worked out and what goes in its header.
#[derive(Debug, Clone)]
pub struct Done {
    pub gcode: String,
    /// The name of the picture and its SHA-256 (none for a calibration grid).
    pub source: Option<(String, String)>,
    pub tools: String,
    pub s_max: u32,
    /// The width of a line of burning, for the picture.
    pub line_mm: f64,
    pub summary: Summary,
    /// What was skipped or could not be done, for the list of notes.
    pub notes: Vec<String>,
}

/// What the status line says.
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Ready,
    ImageOpened {
        name: String,
        w: usize,
        h: usize,
    },
    VectorOpened {
        name: String,
        shapes: usize,
        layers: usize,
    },
    ConfigLoaded(String),
    Done(Summary),
    Written(String),
    NeedImage,
    NeedVector,
    /// The work would turn the laser on and the person has not confirmed it.
    NeedConfirm,
    /// A program that was opened to be seen is not written again.
    NothingToWrite,
    BadValue(Msg),
    SameFile(String),
    /// A library of materials was read: its name and how many materials it holds.
    MaterialsLoaded(String, usize),
    /// Something was done with the project of the suite.
    Suite(Said),
    /// A material was applied to the boxes of the window.
    MaterialApplied(String),
    /// The program was sent to the server under this name and is being followed.
    ServerSent(String),
    /// A material was written in the file of the library: its name and the name of the file.
    MaterialSaved(String, String),
    /// A material was removed from the file of the library: its name and the name of the file.
    MaterialDeleted(String, String),
    /// The person asked to delete a material and must say it again to confirm.
    MaterialDeleteAsk(String),
    /// The size of the marks was taken from the work that is open: the width and the height in mm.
    MarksTaken(f64, f64),
    /// A program that was opened to be seen is sent only when it passes the check and the person ticked the box that says so.
    ServerOpenedRefused,
    /// A saved answer of the controller was read: the name of its file and how many settings it holds.
    ControllerLoaded(String, usize),
    /// The answer of the controller that was read does not agree with the program in something serious.
    ControllerRefused(Vec<crate::grblset::Finding>),
    /// The result of a test was written: the material and the file of the library.
    Recorded(String, String),
    /// The material says what the result says already.
    RecordUnchanged(String),
    /// The result would write over other values and must be asked for again: the material and the values.
    RecordAsk(String, String),
    /// The drawing stands in a grid: how many copies.
    Repeated(usize),
    /// Objects with settings of their own stop a grid: they would reach only the first copy.
    RepeatObjects,
    /// The extra passes were written into the settings file: how many, and the file.
    PassesSaved(usize, String),
    /// There is no settings file to write into.
    NoSettingsFile,
    /// Another library was brought in: how many materials were added and replaced, and the file.
    Merged(usize, usize, String),
    /// Both libraries have these materials with other values.
    MergeAsk(String),
    /// A machine profile was chosen: its name, its full-power value and its limits of power and speed.
    ProfileApplied {
        name: String,
        s_max: u32,
        max_power: f64,
        max_speed: f64,
    },
    Failed(String),
}

impl Status {
    pub fn is_problem(&self) -> bool {
        matches!(
            self,
            Status::NeedImage
                | Status::NeedVector
                | Status::RepeatObjects
                | Status::NoSettingsFile
                | Status::NeedConfirm
                | Status::NothingToWrite
                | Status::ServerOpenedRefused
                | Status::ControllerRefused(_)
                | Status::BadValue(_)
                | Status::SameFile(_)
                | Status::Failed(_)
                | Status::Suite(Said(S::ChangedOnDisk, _))
        )
    }

    pub fn text(&self, lang: Lang) -> String {
        match self {
            Status::Ready => Msg::Ready.tr(lang).to_string(),
            Status::Suite(said) => said.text(lang.code()),
            Status::ImageOpened { name, w, h } => fill(
                Msg::ImageOpened.tr(lang),
                &[name, &w.to_string(), &h.to_string()],
            ),
            Status::Done(Summary::Engraved {
                dots_w,
                dots_h,
                width_mm,
                height_mm,
                rows,
                runs,
                burn_mm,
                seconds,
            }) => fill(
                Msg::Engraved.tr(lang),
                &[
                    &dots_w.to_string(),
                    &dots_h.to_string(),
                    &format!("{width_mm:.1}"),
                    &format!("{height_mm:.1}"),
                    &rows.to_string(),
                    &runs.to_string(),
                    &format!("{burn_mm:.0}"),
                    &format!("{seconds:.0}"),
                ],
            ),
            Status::VectorOpened {
                name,
                shapes,
                layers,
            } => fill(
                Msg::VectorOpened.tr(lang),
                &[name, &shapes.to_string(), &layers.to_string()],
            ),
            Status::ConfigLoaded(name) => fill(Msg::ConfigLoaded.tr(lang), &[name]),
            Status::Done(Summary::Calibrated { squares }) => {
                fill(Msg::Calibrated.tr(lang), &[&squares.to_string()])
            }
            Status::Done(Summary::Cut {
                layers,
                paths,
                cut_mm,
                engrave_mm,
                travel_mm,
                seconds,
            }) => fill(
                Msg::Cutting.tr(lang),
                &[
                    &layers.to_string(),
                    &paths.to_string(),
                    &format!("{cut_mm:.0}"),
                    &format!("{engrave_mm:.0}"),
                    &format!("{travel_mm:.0}"),
                    &format!("{seconds:.0}"),
                ],
            ),
            Status::Done(Summary::Traced {
                contours,
                points,
                cut_mm,
                engrave_mm,
                seconds,
            }) => fill(
                Msg::TraceMade.tr(lang),
                &[
                    &contours.to_string(),
                    &points.to_string(),
                    &format!("{cut_mm:.0}"),
                    &format!("{engrave_mm:.0}"),
                    &format!("{seconds:.0}"),
                ],
            ),
            Status::Done(Summary::Texted {
                chars,
                width_mm,
                height_mm,
                strokes,
            }) => fill(
                Msg::TextMade.tr(lang),
                &[
                    &chars.to_string(),
                    &format!("{width_mm:.1}"),
                    &format!("{height_mm:.1}"),
                    &strokes.to_string(),
                ],
            ),
            Status::Done(Summary::BarcodeMade {
                chars,
                set,
                width_mm,
                height_mm,
            }) => fill(
                Msg::BarcodeMade.tr(lang),
                &[
                    &chars.to_string(),
                    &set.to_string(),
                    &format!("{width_mm:.1}"),
                    &format!("{height_mm:.1}"),
                ],
            ),
            Status::Done(Summary::MarksMade {
                width_mm,
                height_mm,
                arm_mm,
                strokes,
            }) => fill(
                Msg::MarksMade.tr(lang),
                &[
                    &format!("{width_mm:.1}"),
                    &format!("{height_mm:.1}"),
                    &format!("{arm_mm}"),
                    &strokes.to_string(),
                ],
            ),
            Status::Done(Summary::QrMade {
                bytes,
                version,
                modules,
                side_mm,
            }) => fill(
                Msg::QrMade.tr(lang),
                &[
                    &bytes.to_string(),
                    &version.to_string(),
                    &modules.to_string(),
                    &format!("{side_mm:.1}"),
                ],
            ),
            Status::Done(Summary::Focused { lines, length_mm }) => fill(
                Msg::FocusMade.tr(lang),
                &[&lines.to_string(), &format!("{length_mm}")],
            ),
            Status::Done(Summary::FocusGrid {
                rows,
                powers,
                length_mm,
            }) => fill(
                Msg::FocusGridMade.tr(lang),
                &[
                    &rows.to_string(),
                    &powers.to_string(),
                    &format!("{length_mm}"),
                ],
            ),
            Status::Done(Summary::Framed {
                width_mm,
                height_mm,
                laps,
                pilot_percent,
            }) => {
                let (w, h, l) = (
                    format!("{width_mm:.1}"),
                    format!("{height_mm:.1}"),
                    laps.to_string(),
                );
                if *pilot_percent > 0.0 {
                    fill(
                        Msg::FrameDonePilot.tr(lang),
                        &[&w, &h, &l, &format!("{pilot_percent}")],
                    )
                } else {
                    fill(Msg::FrameDone.tr(lang), &[&w, &h, &l])
                }
            }
            Status::Done(Summary::Previewed {
                moves,
                burn_mm,
                travel_mm,
                seconds,
            }) => preview_line(lang, *moves, *burn_mm, *travel_mm, *seconds),
            Status::NeedConfirm => Msg::NeedConfirm.tr(lang).to_string(),
            Status::NothingToWrite => Msg::NothingToWrite.tr(lang).to_string(),
            Status::Written(name) => fill(Msg::Written.tr(lang), &[name]),
            Status::NeedImage => Msg::NeedImage.tr(lang).to_string(),
            Status::NeedVector => Msg::NeedVector.tr(lang).to_string(),
            Status::BadValue(label) => fill(Msg::BadValue.tr(lang), &[label.tr(lang)]),
            Status::SameFile(name) => fill(Msg::SameFile.tr(lang), &[name]),
            Status::MaterialsLoaded(name, n) => {
                fill(Msg::MaterialsLoaded.tr(lang), &[name, &n.to_string()])
            }
            Status::MaterialApplied(name) => {
                let applied = fill(Msg::MaterialApplied.tr(lang), &[name]);
                match crate::commonmat::hazard_warning(name, lang) {
                    Some(warning) => format!("{warning} {applied}"),
                    None => applied,
                }
            }
            Status::ServerSent(name) => fill(Msg::ServerSent.tr(lang), &[name]),
            Status::MarksTaken(w, h) => fill(
                Msg::MarksTaken.tr(lang),
                &[&format!("{w}"), &format!("{h}")],
            ),
            Status::ServerOpenedRefused => Msg::ServerOpenedRefused.tr(lang).to_string(),
            Status::ControllerLoaded(name, n) => {
                fill(Msg::ControllerLoaded.tr(lang), &[name, &n.to_string()])
            }
            Status::ControllerRefused(found) => {
                let list: Vec<String> = found.iter().map(|f| f.text(lang)).collect();
                fill(Msg::ControllerRefused.tr(lang), &[&list.join(" ")])
            }
            Status::Recorded(name, file) => fill(Msg::Recorded.tr(lang), &[name, file]),
            Status::RecordUnchanged(name) => fill(Msg::RecordUnchanged.tr(lang), &[name]),
            Status::RecordAsk(name, list) => fill(Msg::RecordAsk.tr(lang), &[name, list]),
            Status::Merged(added, replaced, file) => fill(
                Msg::Merged.tr(lang),
                &[&added.to_string(), &replaced.to_string(), file],
            ),
            Status::MergeAsk(names) => fill(Msg::MergeAsk.tr(lang), &[names]),
            Status::Repeated(n) => fill(Msg::Repeated.tr(lang), &[&n.to_string()]),
            Status::RepeatObjects => Msg::RepeatObjects.tr(lang).to_string(),
            Status::PassesSaved(n, file) => {
                fill(Msg::PassesSaved.tr(lang), &[&n.to_string(), file])
            }
            Status::NoSettingsFile => Msg::NoSettingsFile.tr(lang).to_string(),
            Status::MaterialSaved(name, file) => fill(Msg::MaterialSaved.tr(lang), &[name, file]),
            Status::MaterialDeleted(name, file) => {
                fill(Msg::MaterialDeleted.tr(lang), &[name, file])
            }
            Status::MaterialDeleteAsk(name) => fill(Msg::MaterialDeleteAsk.tr(lang), &[name]),
            Status::ProfileApplied {
                name,
                s_max,
                max_power,
                max_speed,
            } => fill(
                Msg::ProfileApplied.tr(lang),
                &[
                    name,
                    &s_max.to_string(),
                    &format!("{max_power}"),
                    &format!("{max_speed}"),
                ],
            ),
            Status::Failed(e) => {
                let mut said = crate::lang::localize_note(e, lang);
                if said == *e {
                    said = crate::winwords::refusal(e, lang);
                }
                fill(Msg::Failed.tr(lang), &[&said])
            }
        }
    }
}

/// A material that is being edited: the boxes hold text, and nothing is written until it is saved (and then only if every value is in its range).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialDraft {
    /// The name the material has in the file, `None` for one that is not in the file yet.
    pub original: Option<String>,
    pub name: String,
    pub note: String,
    /// The text of each key, in the order of `materials::KEYS`; an empty box means the material leaves that value as it is.
    pub values: Vec<String>,
}

/// The job that was sent to the server and is followed by a thread of its own; closing the window does not stop it on the server.
pub struct ServerJob(pub server::Follow);

impl std::fmt::Debug for ServerJob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ServerJob")
    }
}

/// A stop of the machine that is being sent.
struct MachineStop(server::MachineStop);

struct MachineLook(server::MachineLook);

impl std::fmt::Debug for MachineLook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MachineLook")
    }
}

impl std::fmt::Debug for MachineStop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MachineStop")
    }
}

/// The state of the whole window.
#[derive(Debug)]
pub struct Window {
    pub lang: Lang,
    pub fields: Vec<Field>,
    pub mode: Mode,
    pub kind: Kind,
    /// The tone curve inverts the picture (black burns least).
    pub tone_invert: bool,
    /// The tone curve stretches the darkest level to black and the lightest to white.
    pub tone_auto_level: bool,
    /// The power of each dot of a picture follows its grey level, with no dots made.
    pub grayscale: bool,
    /// Every line of a picture is burnt from left to right.
    pub one_way: bool,
    /// The library of materials that is loaded, and the file it came from.
    pub materials: Option<Library>,
    pub materials_path: Option<PathBuf>,
    /// The name of the material that was applied last.
    pub material: Option<String>,
    /// The G-code program that is open to be seen, when there is one.
    pub program: Option<ProgramFile>,
    /// What the preview says about the G-code that was worked out or opened: the moves, the lengths, the time and what looks dangerous.
    pub report: Option<preview::Report>,
    /// The work that the frame is made of: the picture or the drawing, whichever was opened or chosen last.
    pub work_mode: Mode,
    /// The person has confirmed that the frame may turn the laser on. Any change to the window takes the confirmation back, and so does writing the frame.
    pub pilot_confirmed: bool,
    /// The overscan is worked out from the feed and the acceleration instead of being typed.
    pub overscan_auto: bool,
    /// The light parts of the picture are the ink when its outline is followed.
    pub trace_invert: bool,
    /// The outline is filled with lines (engraved) instead of being cut.
    pub trace_engrave: bool,
    /// The material the grid is spread around, when it is made from one instead of from the two lists.
    pub cal_material: Option<String>,
    /// The grid made from a material burns the power of each column and the feed of each row next to the squares.
    pub cal_labels: bool,
    /// What the check says about the program that is open (the preview mode only).
    pub check: Option<verify::Verdict>,
    pub picture: Option<Picture>,
    /// The drawing that is open and the table of its layers.
    pub vector: Option<VectorFile>,
    pub rows: Vec<LayerRow>,
    /// The settings read from a file (the limits, the machine, the defaults of a layer...), under what is typed in the window.
    pub settings: Settings,
    pub config_path: Option<PathBuf>,
    /// The files the window has read or written, to notice that one was changed outside.
    pub(crate) outside: crate::outside::Seen,
    /// What was skipped when the drawing was read and planned.
    pub warnings: Vec<String>,
    pub done: Option<Done>,
    pub segs: Vec<Seg>,
    /// The picture of the passes was cut short at [`MAX_SEGMENTS`].
    pub truncated: bool,
    /// A setting changed after the G-code was worked out.
    pub stale: bool,
    pub status: Status,
    pub viewport: Viewport,
    pub show_travel: bool,
    /// The macros of the file of `[macros]`, and why the file was not read.
    pub macro_list: Vec<crate::macros::Macro>,
    pub macro_note: Option<String>,
    /// The person let the next macro move the head; taken back after it is sent.
    pub macros_armed: bool,
    /// The text that the text mode burns.
    pub words: String,
    /// The data that the QR mode burns, and the level of error correction.
    pub qr_data: String,
    pub qr_ecc: QrEcc,
    /// Dynamic (M4) or constant (M3) power in the programs that are worked out.
    pub laser_mode: LaserMode,
    /// The QR code burns its light modules instead of the dark ones.
    pub qr_invert: bool,
    /// The QR code and the text are burnt as their mirror images.
    pub qr_mirror: bool,
    pub text_mirror: bool,
    /// Where the rows of the text start.
    pub text_align: TextAlign,
    /// The positioning marks have a cross in the middle too.
    pub marks_cross: bool,
    /// The data that the barcode mode burns, and whether it is burnt as a mirror image.
    pub barcode_data: String,
    pub barcode_mirror: bool,
    /// The material that is being edited, when there is one.
    pub material_draft: Option<MaterialDraft>,
    /// The material that the person asked to delete once and has to ask for again.
    material_delete_armed: Option<String>,
    /// The job on the server that is followed, when a program was sent.
    pub server_job: Option<ServerJob>,
    /// The name and the text of the program that was last sent.
    pub(crate) server_asked: Option<(String, String)>,
    /// The job that is followed was taken up, not sent from here: nothing says what power and speed it runs at.
    pub(crate) server_job_taken_up: bool,
    /// The emergency stop of the machine that was asked for with no job of its own followed.
    machine_stop: Option<MachineStop>,
    /// The last look at the machine of the server: the address and machine it was made for, and the look.
    machine_look: Option<(String, MachineLook)>,
    /// The login of the panel of the server, kept in memory: the job that is sent uses it when the settings give no token.
    pub login: LoginStore,
    /// The person ticked the box that says that the program that is open is sent as it is (it is asked again for every program that is opened).
    pub send_opened_confirmed: bool,
    /// The material of the common database that is chosen in the panel of materials, the kind of laser, what it does and the thickness typed (mm).
    pub common_id: Option<String>,
    pub common_kind: commonmat::Kind,
    pub common_what: commonmat::What,
    pub common_thickness: String,
    /// The report of the program that was worked out, once it is asked for (it is dropped when anything changes).
    pub report_text: Option<String>,
    /// The project file of the suite the window works on.
    pub suite: SuiteState,
    /// The controller, the extra passes and the results of the tests (`winshop`).
    pub shop: Shop,
    /// The list of the objects of the drawing and the boxes of one of them (`winobjects`).
    pub objects_pane: ObjectsPane,
    /// The book of presets and the layers they are linked to (`winpresets`).
    pub presets_pane: PresetsPane,
    /// The settings folder of the user, where the book of `[presets] book = default` is kept. The program sets it when its window opens ([`Window::set_book_home`]); a window that was not
    /// given one keeps no book of its own, so it reads and writes nothing of the person.
    pub book_home: Option<PathBuf>,
    /// The panel of the camera over the bed, a simulator (`wincamera`).
    pub camera_pane: CameraPane,
    /// The live adjustment of the power and of the speed of a layer (`winlive`).
    pub live_pane: LivePane,
    /// The journal of the jobs (`winjournal`).
    pub journal_pane: JournalPane,
    /// The layout of the parts of the drawing on a sheet (`winnest`).
    pub nest_pane: NestPane,
    /// The results of material tests kept on the server (`winshop`).
    pub tests_pane: TestsPane,
    /// The test fire that lasts while its button is held (`winfire`).
    pub fire: crate::winfire::FirePane,
}

impl Window {
    pub fn new(lang: Lang) -> Window {
        Window {
            lang,
            fields: default_fields(),
            mode: Mode::Engrave,
            kind: Kind::FloydSteinberg,
            tone_invert: false,
            tone_auto_level: false,
            grayscale: false,
            one_way: false,
            materials: None,
            materials_path: None,
            material: None,
            program: None,
            report: None,
            work_mode: Mode::Engrave,
            pilot_confirmed: false,
            overscan_auto: false,
            trace_invert: false,
            trace_engrave: false,
            cal_material: None,
            cal_labels: CalibrateSettings::default().labels,
            check: None,
            picture: None,
            vector: None,
            rows: Vec::new(),
            settings: Settings::default(),
            config_path: None,
            outside: crate::outside::Seen::default(),
            warnings: Vec::new(),
            done: None,
            segs: Vec::new(),
            truncated: false,
            stale: false,
            status: Status::Ready,
            viewport: Viewport::default(),
            show_travel: true,
            macro_list: Vec::new(),
            macro_note: None,
            macros_armed: false,
            words: String::new(),
            qr_data: String::new(),
            qr_ecc: QrSettings::default().ecc,
            laser_mode: LaserMode::default(),
            qr_invert: false,
            qr_mirror: false,
            text_mirror: false,
            text_align: TextAlign::Left,
            marks_cross: MarksSettings::default().centre_cross,
            barcode_data: String::new(),
            barcode_mirror: BarcodeSettings::default().mirror,
            material_draft: None,
            material_delete_armed: None,
            server_job: None,
            server_asked: None,
            server_job_taken_up: false,
            machine_stop: None,
            machine_look: None,
            login: LoginStore::new(),
            fire: Default::default(),
            send_opened_confirmed: false,
            common_id: None,
            common_kind: commonmat::Kind::Diode,
            common_what: commonmat::What::Cut,
            common_thickness: "3".to_string(),
            report_text: None,
            suite: SuiteState::default(),
            shop: Shop::default(),
            objects_pane: ObjectsPane::default(),
            presets_pane: PresetsPane::default(),
            book_home: None,
            camera_pane: CameraPane::default(),
            live_pane: LivePane::default(),
            journal_pane: JournalPane::default(),
            nest_pane: NestPane::default(),
            tests_pane: TestsPane::default(),
        }
    }

    pub fn has_work(&self) -> bool {
        self.picture.is_some()
            || self.vector.is_some()
            || self.program.is_some()
            || self.done.is_some()
    }

    /// Whether there is something to write: not a program that was opened to be seen.
    pub fn can_export(&self) -> bool {
        self.mode != Mode::Preview && self.can_compute()
    }

    /// Whether there is a program to send to the server: the one the window works out, or one that was opened to be seen (which is sent only after the check and the confirmation).
    pub fn can_send(&self) -> bool {
        if self.mode == Mode::Preview {
            self.program.is_some()
        } else {
            self.can_export()
        }
    }

    /// Whether the G-code can be worked out now.
    pub fn can_compute(&self) -> bool {
        match self.mode {
            Mode::Calibrate | Mode::Focus | Mode::Text | Mode::Qr | Mode::Marks | Mode::Barcode => {
                true
            }
            Mode::Frame => self.framed_mode().is_some(),
            Mode::Preview => self.program.is_some(),
            Mode::Engrave => self.picture.is_some(),
            Mode::Cut => self.vector.is_some(),
            Mode::Trace => self.picture.is_some(),
        }
    }

    pub(crate) fn mark_stale(&mut self) {
        // whatever changes, the laser is not lit unless the person says it again
        self.pilot_confirmed = false;
        self.report_text = None;
        self.objects_pane.rows = None;
        if self.done.is_some() {
            self.stale = true;
        }
    }

    /// Writes a setting that the person typed.
    pub fn set_field(&mut self, i: usize, text: String) {
        if let Some(f) = self.fields.get_mut(i) {
            if f.text != text {
                f.text = text;
                self.mark_stale();
            }
        }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        if self.mode != mode {
            self.mode = mode;
            if matches!(mode, Mode::Engrave | Mode::Cut | Mode::Trace) {
                self.work_mode = mode;
            }
            self.mark_stale();
        }
    }

    /// Writes the text that the text mode burns.
    pub fn set_words(&mut self, words: String) {
        if self.words != words {
            self.words = words;
            self.mark_stale();
        }
    }

    /// Writes the data that the QR mode burns.
    pub fn set_qr_data(&mut self, data: String) {
        if self.qr_data != data {
            self.qr_data = data;
            self.mark_stale();
        }
    }

    pub fn set_laser_mode(&mut self, mode: LaserMode) {
        if self.laser_mode != mode {
            self.laser_mode = mode;
            self.mark_stale();
        }
    }

    /// A program worked out with `M4` in the mode of the window; constant power takes its run-up from the box of the overscan.
    fn in_power_mode(&self, gcode: String) -> Result<String, Status> {
        if self.laser_mode == LaserMode::Dynamic {
            return Ok(gcode);
        }
        // with the automatic run-up the box is hidden and what it holds is old: the run-up comes from the fastest move of the program
        let run_up = if self.overscan_auto {
            let limits = crate::verify::Limits {
                s_max: self.whole(Key::SMax, 1.0, 100_000.0)?,
                ..crate::verify::Limits::default()
            };
            let feed = crate::verify::verify(gcode.as_bytes(), &limits)
                .map_err(Status::Failed)?
                .max_feed;
            overscan_for(feed, self.number(Key::Accel)?).map_err(Status::Failed)?
        } else {
            self.number(Key::Overscan)?
        };
        self.laser_mode
            .apply(&gcode, run_up)
            .map(|w| w.gcode)
            .map_err(Status::Failed)
    }

    pub fn set_qr_ecc(&mut self, ecc: QrEcc) {
        if self.qr_ecc != ecc {
            self.qr_ecc = ecc;
            self.mark_stale();
        }
    }

    pub fn set_qr_mirror(&mut self, on: bool) {
        if self.qr_mirror != on {
            self.qr_mirror = on;
            self.mark_stale();
        }
    }

    /// Writes the data that the barcode mode burns.
    pub fn set_barcode_data(&mut self, data: String) {
        if self.barcode_data != data {
            self.barcode_data = data;
            self.mark_stale();
        }
    }

    pub fn set_barcode_mirror(&mut self, on: bool) {
        if self.barcode_mirror != on {
            self.barcode_mirror = on;
            self.mark_stale();
        }
    }

    pub fn set_marks_cross(&mut self, on: bool) {
        if self.marks_cross != on {
            self.marks_cross = on;
            self.mark_stale();
        }
    }

    pub fn set_text_align(&mut self, align: TextAlign) {
        if self.text_align != align {
            self.text_align = align;
            self.mark_stale();
        }
    }

    pub fn set_text_mirror(&mut self, on: bool) {
        if self.text_mirror != on {
            self.text_mirror = on;
            self.mark_stale();
        }
    }

    pub fn set_qr_invert(&mut self, on: bool) {
        if self.qr_invert != on {
            self.qr_invert = on;
            self.mark_stale();
        }
    }

    pub fn set_kind(&mut self, kind: Kind) {
        if self.kind != kind {
            self.kind = kind;
            self.mark_stale();
        }
    }

    pub fn set_tone_invert(&mut self, on: bool) {
        if self.tone_invert != on {
            self.tone_invert = on;
            self.mark_stale();
        }
    }

    pub fn set_tone_auto_level(&mut self, on: bool) {
        if self.tone_auto_level != on {
            self.tone_auto_level = on;
            self.mark_stale();
        }
    }

    pub fn set_grayscale(&mut self, on: bool) {
        if self.grayscale != on {
            self.grayscale = on;
            self.mark_stale();
        }
    }

    pub fn set_one_way(&mut self, on: bool) {
        if self.one_way != on {
            self.one_way = on;
            self.mark_stale();
        }
    }

    /// How the lines of a picture are burnt, from the switches and the boxes.
    pub fn sweep(&self) -> Result<Sweep, Status> {
        let sweep = Sweep {
            one_way: self.one_way,
            scan_offset_mm: self.number(Key::ScanOffset)?,
            dot_correction_mm: self.number(Key::DotCorrection)?,
        };
        sweep
            .validate(self.number(Key::DotMm)?)
            .map_err(Status::Failed)?;
        Ok(sweep)
    }

    pub fn set_trace_invert(&mut self, on: bool) {
        if self.trace_invert != on {
            self.trace_invert = on;
            self.mark_stale();
        }
    }

    pub fn set_trace_engrave(&mut self, on: bool) {
        if self.trace_engrave != on {
            self.trace_engrave = on;
            self.mark_stale();
        }
    }

    /// Makes the grid from a material of the library (`None` goes back to the two lists). A name that the library does not have is refused.
    pub fn set_cal_material(&mut self, name: Option<&str>) -> bool {
        let found = match name {
            None => None,
            Some(n) => match self.materials.as_ref().and_then(|l| l.find(n)) {
                Some(m) => Some(m.name.clone()),
                None => {
                    self.status =
                        Status::Failed(Word::NoMaterialNamed.with(self.lang, &[n.trim()]));
                    return false;
                }
            },
        };
        if self.cal_material != found {
            self.cal_material = found;
            self.mark_stale();
        }
        if let Some(name) = self.cal_material.clone() {
            if crate::commonmat::hazard_warning(&name, self.lang).is_some() {
                self.status = Status::MaterialApplied(name);
            }
        }
        true
    }

    pub fn set_cal_labels(&mut self, on: bool) {
        if self.cal_labels != on {
            self.cal_labels = on;
            self.mark_stale();
        }
    }

    pub fn set_overscan_auto(&mut self, on: bool) {
        if self.overscan_auto != on {
            self.overscan_auto = on;
            self.mark_stale();
        }
    }

    fn field(&self, key: Key) -> &Field {
        // every key has its field: `default_fields` makes one for each
        self.fields
            .iter()
            .find(|f| f.key == key)
            .unwrap_or(&self.fields[0])
    }

    fn number(&self, key: Key) -> Result<f64, Status> {
        let f = self.field(key);
        f.text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or(Status::BadValue(f.label))
    }

    fn whole(&self, key: Key, lo: f64, hi: f64) -> Result<u32, Status> {
        let v = self.number(key)?;
        if v.fract() == 0.0 && (lo..=hi).contains(&v) {
            Ok(v as u32)
        } else {
            Err(Status::BadValue(self.field(key).label))
        }
    }

    /// A list of numbers separated by commas.
    fn list(&self, key: Key) -> Result<Vec<f64>, Status> {
        let f = self.field(key);
        f.text
            .split(',')
            .map(|p| {
                p.trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or(Status::BadValue(f.label))
            })
            .collect()
    }

    /// The tone curve of the boxes and the two switches, checked the way the command line checks it.
    pub fn tone(&self) -> Result<Tone, Status> {
        let t = Tone {
            brightness: self.number(Key::Brightness)?,
            contrast: self.number(Key::Contrast)?,
            gamma: self.number(Key::Gamma)?,
            invert: self.tone_invert,
            auto_level: self.tone_auto_level,
        };
        t.validate().map_err(Status::Failed)?;
        Ok(t)
    }

    /// The limit of power (a percent of full power) and the limit of speed (mm/min) of the boxes.
    pub fn limits(&self) -> Result<(f64, f64), Status> {
        let power = self.number(Key::MaxPower)?;
        safety::validate_max(power).map_err(|_| Status::BadValue(Msg::MaxPower))?;
        let speed = self.number(Key::MaxSpeed)?;
        safety::validate_max_speed(speed).map_err(|_| Status::BadValue(Msg::MaxSpeed))?;
        Ok((power, speed))
    }

    /// The full power of the controller as the box says it, when it is a number in range.
    pub(crate) fn typed_s_max(&self) -> Option<u32> {
        self.whole(Key::SMax, 1.0, 100_000.0).ok()
    }

    /// The parameters of the laser from the settings, checked the way the command line checks them.
    pub fn params(&self) -> Result<Params, Status> {
        let feed = self.number(Key::Feed)?;
        let overscan = if self.overscan_auto {
            overscan_for(feed, self.number(Key::Accel)?).map_err(Status::Failed)?
        } else {
            self.number(Key::Overscan)?
        };
        let p = Params {
            pixel_mm: self.number(Key::DotMm)?,
            feed_mm_min: feed,
            s_max: self.whole(Key::SMax, 1.0, 100_000.0)?,
            power_percent: self.number(Key::Power)?,
            overscan_mm: overscan,
            origin: (self.number(Key::OriginX)?, self.number(Key::OriginY)?),
        };
        p.validate().map_err(Status::Failed)?;
        // a power or a speed over the limit is refused, never lowered
        let (max_power, max_speed) = self.limits()?;
        safety::check_power("the power", p.power_percent, max_power).map_err(Status::Failed)?;
        safety::check_speed("the speed", p.feed_mm_min, max_speed).map_err(Status::Failed)?;
        Ok(p)
    }

    /// The `S` of full power the box holds, or the one of the settings while the box does not hold one.
    pub(crate) fn s_max_of_box(&self) -> u32 {
        self.whole(Key::SMax, 1.0, 100_000.0)
            .unwrap_or(self.settings.machine.s_max)
    }

    /// The way the picture becomes dots.
    pub fn method(&self) -> Result<Method, Status> {
        Ok(match self.kind {
            Kind::FloydSteinberg => Method::FloydSteinberg,
            Kind::Atkinson => Method::Atkinson,
            Kind::Bayer => Method::Bayer,
            Kind::Jarvis => Method::Jarvis,
            Kind::Stucki => Method::Stucki,
            Kind::Sierra => Method::Sierra,
            Kind::Burkes => Method::Burkes,
            Kind::Halftone => Method::Halftone,
            Kind::Newsprint => Method::Newsprint,
            Kind::Threshold => {
                Method::Threshold(self.number(Key::Threshold)?.clamp(0.0, 255.0) as u8)
            }
        })
    }

    /// The name of the picture that is open.
    pub fn picture_name(&self) -> Option<String> {
        self.picture.as_ref().map(|p| p.name.clone())
    }

    /// The name of the file the work is made from: the drawing when the program is cutting, the picture otherwise.
    pub fn current_name(&self) -> Option<String> {
        match self.mode {
            Mode::Cut => self.vector.as_ref().map(|v| v.name.clone()),
            Mode::Preview => self.program.as_ref().map(|p| p.name.clone()),
            _ => self.picture_name(),
        }
    }

    /// The folder of the file that is open, where the window of files starts.
    pub fn work_folder(&self) -> Option<PathBuf> {
        let path = match self.mode {
            Mode::Cut => self.vector.as_ref().map(|v| &v.path),
            Mode::Preview => self.program.as_ref().map(|p| &p.path),
            _ => self.picture.as_ref().map(|p| &p.path),
        };
        path.and_then(|p| p.parent().map(Path::to_path_buf))
            .filter(|p| !p.as_os_str().is_empty())
    }

    /// The name offered for the G-code to write.
    pub fn suggested_output_for(&self, job: Job) -> Option<PathBuf> {
        if job == Job::SaveObjects {
            return Some(PathBuf::from("objects.cfg"));
        }
        if job == Job::NewMaterials {
            return Some(PathBuf::from("materials.cfg"));
        }
        if job != Job::ExportGcode || self.mode == Mode::Preview {
            return None;
        }
        match (&self.picture, self.mode) {
            (_, Mode::Cut) if self.vector.is_some() => {
                let v = self.vector.as_ref()?;
                let stem = v.path.file_stem()?.to_string_lossy().into_owned();
                Some(v.path.with_file_name(format!("{stem}.nc")))
            }
            (Some(p), Mode::Engrave | Mode::Trace) => {
                let stem = p.path.file_stem()?.to_string_lossy().into_owned();
                Some(p.path.with_file_name(format!("{stem}.nc")))
            }
            (_, Mode::Focus) => Some(PathBuf::from("focus.nc")),
            (_, Mode::Text) => Some(PathBuf::from("text.nc")),
            (_, Mode::Qr) => Some(PathBuf::from("qr.nc")),
            (_, Mode::Marks) => Some(PathBuf::from("marks.nc")),
            (_, Mode::Barcode) => Some(PathBuf::from("barcode.nc")),
            (_, Mode::Frame) => Some(PathBuf::from("frame.nc")),
            _ => Some(PathBuf::from("calibration.nc")),
        }
    }

    /// Opens a PNG or PGM picture.
    pub fn open_image(&mut self, path: &Path) -> bool {
        let loaded = read_file(path).and_then(|bytes| {
            let max = self.settings.read.limits.max_bitmap_pixels;
            let gray = crate::picfmt::from_any(&bytes, max)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            Ok((bytes, gray))
        });
        match loaded {
            Ok((bytes, gray)) => {
                self.status = Status::ImageOpened {
                    name: name_of(path),
                    w: gray.w,
                    h: gray.h,
                };
                self.picture = Some(Picture {
                    path: path.to_path_buf(),
                    name: name_of(path),
                    bytes,
                    gray,
                });
                // what was worked out from the old picture is not valid any more; the outline stays the way of working when it was chosen
                let tracing = self.mode == Mode::Trace;
                self.work_mode = if tracing { Mode::Trace } else { Mode::Engrave };
                if matches!(
                    self.mode,
                    Mode::Engrave | Mode::Cut | Mode::Preview | Mode::Trace
                ) {
                    if !tracing {
                        self.mode = Mode::Engrave;
                    }
                    self.warnings.clear();
                    self.done = None;
                    self.segs.clear();
                    self.stale = false;
                    self.truncated = false;
                }
                true
            }
            Err(e) => {
                self.status = Status::Failed(e);
                false
            }
        }
    }

    /// Opens a G-code program (this program's or another's) to see: its path is drawn and the preview says its time and what looks dangerous. It is read as text and never run, and the
    /// window never writes it again.
    pub fn open_gcode(&mut self, path: &Path) -> bool {
        let loaded = read_file(path).and_then(|bytes| {
            Ok(ProgramFile {
                path: path.to_path_buf(),
                name: name_of(path),
                text: crate::vector::decode_text(&bytes)
                    .map_err(|e| format!("{}: {e}", path.display()))?
                    .to_owned(),
            })
        });
        let program = match loaded {
            Ok(p) => p,
            Err(e) => {
                self.status = Status::Failed(e);
                return false;
            }
        };
        // the program is checked before it replaces what was open
        let before = (self.program.take(), self.mode);
        self.program = Some(program);
        self.mode = Mode::Preview;
        self.send_opened_confirmed = false;
        if self.compute() {
            self.stale = false;
            true
        } else {
            let failure = self.status.clone();
            self.program = before.0;
            self.mode = before.1;
            self.status = failure;
            false
        }
    }

    /// Opens a file chosen or dropped on the window: a drawing (SVG, DXF) or a picture (anything else, which the reader of pictures refuses when it is not one).
    pub fn open_dropped(&mut self, path: &Path) -> bool {
        match extension_of(path).as_str() {
            "eh3d" => self.suite_open(path),
            "svg" | "dxf" | "plt" | "hpgl" | "lbrn2" | "lbrn" => self.open_vector(path),
            "png" | "pgm" | "pbm" | "ppm" | "pam" | "pnm" | "bmp" | "gif" | "jpg" | "jpeg"
            | "tif" | "tiff" | "tga" | "qoi" => self.open_image(path),
            "nc" | "ngc" | "gcode" | "gc" | "tap" => self.open_gcode(path),
            _ => {
                self.status = Status::Failed(format!(
                    "{}: not a file this program reads (a picture, SVG, DXF, HP-GL, LBRN2, G-code)",
                    path.display()
                ));
                false
            }
        }
    }

    /// How the drawing is read, from the boxes of the window.
    pub(crate) fn read_options(&self) -> Result<ReadOptions, Status> {
        let mut o = self.settings.read;
        o.dpi = self.number(Key::Dpi)?;
        o.tolerance_mm = self.number(Key::Tolerance)?;
        o.validate().map_err(Status::Failed)?;
        Ok(o)
    }

    /// The settings of a layer from its row: what the settings file says for it with what is typed in the table over it.
    pub(crate) fn layer_params(&self, row: &LayerRow) -> Result<LayerParams, Status> {
        let num = |f: LayerField| {
            row.fields[f as usize]
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or(Status::BadValue(f.label()))
        };
        let whole = |f: LayerField| {
            let v = num(f)?;
            if v.fract() == 0.0 && (0.0..=1_000_000.0).contains(&v) {
                Ok(v as u32)
            } else {
                Err(Status::BadValue(f.label()))
            }
        };
        let mut p = self.settings.params_for(&row.key);
        p.mode = row.mode;
        p.kerf_side = row.kerf_side;
        p.hatch_cross = row.hatch_cross;
        p.air = row.air;
        p.power_percent = num(LayerField::Power)?;
        p.speed_mm_min = num(LayerField::Speed)?;
        p.passes = whole(LayerField::Passes)?;
        p.focus_step_mm = num(LayerField::Focus)?;
        p.kerf_mm = num(LayerField::Kerf)?;
        p.tabs = whole(LayerField::Tabs)?;
        p.tab_width_mm = num(LayerField::TabWidth)?;
        p.hatch_angle_deg = num(LayerField::HatchAngle)?;
        p.hatch_spacing_mm = num(LayerField::HatchSpacing)?;
        p.perf_cut_mm = num(LayerField::PerfCut)?;
        p.perf_gap_mm = num(LayerField::PerfGap)?;
        Ok(p)
    }

    /// All the settings of the vector work: the file of settings under the boxes of the window and the table of layers.
    pub fn vector_settings(&self) -> Result<Settings, Status> {
        let s = self.layer_settings()?;
        for ov in &s.objects.overrides {
            self.material_ceiling_of(ov).map_err(Status::Failed)?;
        }
        Ok(s)
    }

    /// [`Window::vector_settings`] without the ceiling of the material over the objects (the list of the objects says that one by one).
    pub(crate) fn layer_settings(&self) -> Result<Settings, Status> {
        let mut s = self.settings.clone();
        s.read = self.read_options()?;
        s.machine.s_max = self.whole(Key::SMax, 1.0, 100_000.0)?;
        (s.machine.max_power_percent, s.machine.max_speed_mm_min) = self.limits()?;
        s.machine.overscan_mm = self.number(Key::Overscan)?;
        s.machine.laser_mode = self.laser_mode;
        s.machine.origin = (self.number(Key::OriginX)?, self.number(Key::OriginY)?);
        s.layers = self
            .rows
            .iter()
            .map(|r| Ok((r.key.clone(), self.layer_params(r)?)))
            .collect::<Result<_, Status>>()?;
        s.sublayers = self.sublayers_of_window()?;
        if self.overscan_auto {
            let fastest = s
                .layers
                .iter()
                .map(|(_, p)| p)
                .chain(s.sublayers.iter().map(|sub| &sub.params))
                .filter(|p| p.mode != LayerMode::Skip)
                .map(|p| p.speed_mm_min)
                .fold(0.0, f64::max);
            if fastest > 0.0 {
                s.machine.overscan_mm =
                    overscan_for(fastest, self.number(Key::Accel)?).map_err(Status::Failed)?;
            }
        }
        s.merge_doubled = self.shop.merge_doubled;
        s.validate().map_err(Status::Failed)?;
        for p in s
            .layers
            .iter()
            .map(|(_, p)| p)
            .chain(s.sublayers.iter().map(|sub| &sub.params))
            .filter(|p| p.mode != LayerMode::Skip)
        {
            self.material_ceiling(p.power_percent, p.speed_mm_min)?;
        }
        Ok(s)
    }

    /// Opens an SVG or DXF drawing and builds the table of its layers; the program then cuts instead of engraving.
    pub fn open_vector(&mut self, path: &Path) -> bool {
        let opened = self.read_options().and_then(|opts| {
            let bytes =
                read_file_up_to(path, opts.limits.max_file_bytes as u64).map_err(Status::Failed)?;
            read_vector(path, bytes, &opts)
        });
        match opened {
            Ok(file) => {
                self.show_vector(file);
                true
            }
            Err(s) => {
                self.status = s;
                false
            }
        }
    }

    /// Makes a drawing that was read the drawing of the work.
    pub(crate) fn show_vector(&mut self, file: VectorFile) {
        self.warnings = file.drawing.warnings.clone();
        let name = file.name.clone();
        let shapes = file.drawing.shapes.len();
        self.vector = Some(file);
        self.shop.repeated = None;
        self.objects_pane = ObjectsPane::default();
        self.rebuild_rows();
        self.presets_restore_links();
        self.mode = Mode::Cut;
        self.work_mode = Mode::Cut;
        self.done = None;
        self.segs.clear();
        self.stale = false;
        self.truncated = false;
        self.status = Status::VectorOpened {
            name,
            shapes,
            layers: self.rows.len(),
        };
    }

    /// The table of layers of the drawing that is open, with what the settings say for each.
    fn rebuild_rows(&mut self) {
        let Some(v) = &self.vector else {
            self.rows.clear();
            self.shop.passes.clear();
            return;
        };
        self.rows = layer_list(&v.drawing, &self.settings)
            .iter()
            .map(|l| {
                let named = self.settings.layers.iter().any(|(n, _)| *n == l.key);
                let hint = v.hints.iter().find(|(k, _)| *k == l.key).map(|(_, p)| *p);
                let params = match (named, hint) {
                    (false, Some(p)) => p,
                    _ => self.settings.params_for(&l.key),
                };
                LayerRow::new(&l.key, l.shapes, &params)
            })
            .collect();
        self.rebuild_passes();
    }

    fn put(&mut self, key: Key, text: String) {
        if let Some(f) = self.fields.iter_mut().find(|f| f.key == key) {
            f.text = text;
        }
    }

    /// Reads a file of settings: the boxes of the window and the table of layers take what it says.
    pub fn load_config(&mut self, path: &Path) -> bool {
        // a file outside the folders that already hold is not read; the folders of the file it brings can only narrow them, and a bad list leaves the window as it was
        let loaded = crate::pathlist::check_read(path)
            .map_err(|e| format!("{}: {e}", path.display()))
            .and_then(|()| vconfig::load(path))
            .and_then(|s| crate::pathlist::bind(&s.paths.allowed).map(|()| s));
        match loaded {
            Ok(s) => {
                self.apply_settings(s);
                self.config_path = Some(path.to_path_buf());
                self.outside.remember(path);
                self.status = Status::ConfigLoaded(name_of(path));
                true
            }
            Err(e) => {
                self.status = Status::Failed(e);
                false
            }
        }
    }

    /// The boxes of the window and the table of layers take what the settings say.
    pub(crate) fn apply_settings(&mut self, s: Settings) {
        let t = |v: f64| format!("{v}");
        self.put(Key::Dpi, t(s.read.dpi));
        self.put(Key::Tolerance, t(s.read.tolerance_mm));
        self.put(Key::SMax, s.machine.s_max.to_string());
        self.put(Key::Overscan, t(s.machine.overscan_mm));
        self.put(Key::OriginX, t(s.machine.origin.0));
        self.put(Key::OriginY, t(s.machine.origin.1));
        self.put(Key::ZStart, t(s.focus.z_start_mm));
        self.put(Key::ZStep, t(s.focus.z_step_mm));
        self.put(Key::FocusLines, s.focus.steps.to_string());
        self.put(Key::FocusLength, t(s.focus.length_mm));
        self.put(Key::FocusSpacing, t(s.focus.spacing_mm));
        self.put(Key::FocusFeed, t(s.focus.feed_mm_min));
        self.put(Key::FocusPower, t(s.focus.power_percent));
        self.load_macros(&s.macros_file);
        self.load_presets_book(&s.presets_book);
        self.put(Key::FrameMargin, t(s.frame.margin_mm));
        // a pilot power in the file is only a value to show: the laser still needs the confirmation of the person
        self.put(Key::FramePilot, t(s.frame.pilot_percent));
        self.put(Key::FrameLaps, s.frame.laps.to_string());
        self.put(Key::FrameFeed, t(s.frame.feed_mm_min));
        self.put(Key::MaxPower, t(s.machine.max_power_percent));
        self.put(Key::MaxSpeed, t(s.machine.max_speed_mm_min));
        self.put(Key::LaserWatts, t(s.machine.laser_watts));
        self.put(Key::Gamma, t(s.tone.gamma));
        self.put(Key::Contrast, t(s.tone.contrast));
        self.put(Key::Brightness, t(s.tone.brightness));
        self.tone_invert = s.tone.invert;
        self.tone_auto_level = s.tone.auto_level;
        self.grayscale = s.raster.grayscale;
        self.one_way = s.raster.one_way;
        self.put(Key::MinPower, t(s.raster.min_power_percent));
        self.put(Key::ScanOffset, t(s.raster.scan_offset_mm));
        self.put(Key::DotCorrection, t(s.raster.dot_correction_mm));
        self.put(Key::TraceThreshold, s.trace.threshold.to_string());
        self.put(Key::TraceSimplify, t(s.trace.simplify_mm));
        self.put(Key::TraceMinArea, t(s.trace.min_area_mm2));
        self.trace_invert = s.trace.invert;
        self.put(Key::CalSteps, s.calibrate.steps.to_string());
        self.put(Key::CalSpread, t(s.calibrate.spread_percent));
        self.put(Key::CalLabelMm, t(s.calibrate.label_mm));
        self.put(Key::CalMinPower, t(s.calibrate.min_power_percent));
        self.put(Key::CalMinFeed, t(s.calibrate.min_feed_mm_min));
        self.cal_labels = s.calibrate.labels;
        self.put(Key::VerifyOverscan, t(s.verify.overscan_mm));
        self.put(Key::TextHeight, t(s.text.height_mm));
        self.put(Key::TextMaxHeight, t(s.text.max_height_mm));
        self.put(Key::TextSpacing, t(s.text.spacing_percent));
        self.put(Key::TextLineSpacing, t(s.text.line_spacing_percent));
        self.put(Key::TextPower, t(s.text.power_percent));
        self.put(Key::TextSpeed, t(s.text.speed_mm_min));
        self.put(Key::TextPasses, s.text.passes.to_string());
        self.put(Key::TextMaxChars, s.text.max_chars.to_string());
        self.put(Key::TextMaxMinutes, t(s.text.max_minutes));
        self.put(Key::QrModule, t(s.qr.module_mm));
        self.put(Key::QrLine, t(s.qr.line_mm));
        self.put(Key::QrPower, t(s.qr.power_percent));
        self.put(Key::QrSpeed, t(s.qr.speed_mm_min));
        self.put(Key::QrPasses, s.qr.passes.to_string());
        self.put(Key::QrMaxBytes, s.qr.max_bytes.to_string());
        self.put(Key::QrMaxVersion, s.qr.max_version.to_string());
        self.put(Key::QrMaxSize, t(s.qr.max_size_mm));
        self.put(Key::QrMaxLines, s.qr.max_lines.to_string());
        self.put(Key::QrOverscan, t(s.qr.overscan_mm));
        self.put(Key::QrMaxMinutes, t(s.qr.max_minutes));
        self.put(Key::QrBorder, s.qr.border_modules.to_string());
        self.put(Key::MarksArm, t(s.marks.arm_mm));
        self.put(Key::MarksMargin, t(s.marks.margin_mm));
        self.put(Key::MarksPower, t(s.marks.power_percent));
        self.put(Key::MarksSpeed, t(s.marks.speed_mm_min));
        self.put(Key::MarksPasses, s.marks.passes.to_string());
        self.marks_cross = s.marks.centre_cross;
        self.put(Key::BarcodeModule, t(s.barcode.module_mm));
        self.put(Key::BarcodeHeight, t(s.barcode.height_mm));
        self.put(Key::BarcodeLine, t(s.barcode.line_mm));
        self.put(Key::BarcodePower, t(s.barcode.power_percent));
        self.put(Key::BarcodeSpeed, t(s.barcode.speed_mm_min));
        self.put(Key::BarcodePasses, s.barcode.passes.to_string());
        self.put(Key::BarcodeMaxChars, s.barcode.max_chars.to_string());
        self.put(Key::BarcodeMaxWidth, t(s.barcode.max_width_mm));
        self.put(Key::BarcodeMaxLines, s.barcode.max_lines.to_string());
        self.put(Key::BarcodeMaxMinutes, t(s.barcode.max_minutes));
        self.barcode_mirror = s.barcode.mirror;
        self.qr_ecc = s.qr.ecc;
        self.laser_mode = s.machine.laser_mode;
        self.shop.merge_doubled = s.merge_doubled;
        self.shop.s_max_warns = s.verify.s_max_mismatch_warns;
        self.qr_invert = s.qr.invert;
        self.qr_mirror = s.qr.mirror;
        self.text_mirror = s.text.mirror;
        self.text_align = s.text.align;
        // a settings file holds no overrides of objects: the ones of the work stay
        let objects = std::mem::take(&mut self.settings.objects);
        // a confirmation was given for the values that were in force
        self.fire_disarm();
        self.settings = s;
        self.settings.objects = objects;
        self.rebuild_rows();
        self.presets_restore_links();
        self.mark_stale();
    }

    /// Reads the settings file that is named by `PHOENIX_LASER_CONFIG`, or `phoenix-laser.cfg` in the folder the program runs in, when there is one.
    pub fn load_default_config(&mut self) {
        let path = std::env::var_os("PHOENIX_LASER_CONFIG")
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from("phoenix-laser.cfg")).filter(|p| p.is_file()));
        if let Some(p) = path {
            self.load_config(&p);
        }
        self.load_default_materials();
    }

    /// Reads a library of materials; the materials are then offered by name.
    pub fn load_materials(&mut self, path: &Path) -> bool {
        match materials::load(path) {
            Ok(lib) => {
                self.status = Status::MaterialsLoaded(name_of(path), lib.materials.len());
                self.materials = Some(lib);
                self.materials_path = Some(path.to_path_buf());
                self.material = None;
                self.material_draft = None;
                self.material_delete_armed = None;
                self.shop.record_armed = None;
                self.shop.merge_pending = None;
                true
            }
            Err(e) => {
                self.status = Status::Failed(e);
                false
            }
        }
    }

    /// Reads the library named by `PHOENIX_LASER_MATERIALS`, the way the command line does, when there is one.
    pub fn load_default_materials(&mut self) {
        if let Some(p) = std::env::var_os("PHOENIX_LASER_MATERIALS")
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty())
        {
            self.load_materials(&p);
        }
    }

    /// The names of the machine profiles of the settings file, in the order of the file.
    pub fn profile_names(&self) -> Vec<String> {
        self.settings
            .profiles
            .iter()
            .map(|p| p.name.clone())
            .collect()
    }

    /// Makes a machine profile of the settings file the machine, like `--profile` does: its values win over `[machine]`, and the boxes of the full-power value and of the two limits take
    /// them (the person can still change a box afterwards, and the limits hold over what the boxes say). A profile that the file does not have changes nothing.
    pub fn apply_profile(&mut self, name: &str) -> bool {
        let mut s = self.settings.clone();
        if let Err(e) = s.apply_profile(name).and_then(|()| s.validate()) {
            self.status = Status::Failed(e);
            return false;
        }
        let m = s.machine;
        self.put(Key::SMax, m.s_max.to_string());
        self.put(Key::MaxPower, format!("{}", m.max_power_percent));
        self.put(Key::MaxSpeed, format!("{}", m.max_speed_mm_min));
        self.put(Key::LaserWatts, format!("{}", m.laser_watts));
        self.laser_mode = m.laser_mode;
        self.status = Status::ProfileApplied {
            name: s.profile.clone().unwrap_or_default(),
            s_max: m.s_max,
            max_power: m.max_power_percent,
            max_speed: m.max_speed_mm_min,
        };
        self.settings = s;
        self.mark_stale();
        true
    }

    /// The names of the materials of the library, in the order of the file.
    pub fn material_names(&self) -> Vec<String> {
        self.materials
            .as_ref()
            .map(|l| l.materials.iter().map(|m| m.name.clone()).collect())
            .unwrap_or_default()
    }

    /// Puts what a material says in the boxes of the window (what it leaves out stays as it is), like `--material` does before the options: the power, the speed, the dot, the dithering,
    /// the tone curve and the settings of every layer of the drawing. The limits still hold when the work is made.
    pub fn apply_material(&mut self, name: &str) -> bool {
        let Some(m) = self.materials.as_ref().and_then(|l| l.find(name)).cloned() else {
            self.status = Status::Failed(Word::NoMaterialNamed.with(self.lang, &[name.trim()]));
            return false;
        };
        self.apply_material_values(&m);
        self.material = Some(m.name.clone());
        self.mark_stale();
        self.status = Status::MaterialApplied(m.name);
        true
    }

    fn apply_material_values(&mut self, m: &Material) {
        let t = |v: f64| format!("{v}");
        if let Some(v) = m.power {
            self.put(Key::Power, t(v));
        }
        if let Some(v) = m.speed {
            self.put(Key::Feed, t(v));
        }
        if let Some(v) = m.dot {
            self.put(Key::DotMm, t(v));
        }
        if let Some(v) = m.overscan {
            self.put(Key::Overscan, t(v));
            self.overscan_auto = false;
        }
        if let Some(v) = m.gamma {
            self.put(Key::Gamma, t(v));
        }
        if let Some(v) = m.contrast {
            self.put(Key::Contrast, t(v));
        }
        if let Some(v) = m.brightness {
            self.put(Key::Brightness, t(v));
        }
        if let Some(v) = m.invert {
            self.tone_invert = v;
        }
        if let Some(v) = m.auto_level {
            self.tone_auto_level = v;
        }
        if let Some(v) = m.threshold {
            self.put(Key::Threshold, v.to_string());
        }
        if let Some(word) = &m.dither {
            if let Some(kind) = Kind::from_word(word) {
                self.kind = kind;
            }
        }
        for i in 0..self.rows.len() {
            let key = self.rows[i].key.clone();
            let shapes = self.rows[i].shapes;
            let mut p = self
                .layer_params(&self.rows[i])
                .unwrap_or_else(|_| self.settings.params_for(&key));
            m.apply_to_layer(&mut p);
            let chosen = self.rows[i].air_chosen;
            self.rows[i] = LayerRow::new(&key, shapes, &p);
            self.rows[i].air_chosen = chosen;
        }
    }

    /// The draft of a material of the library, with the text of each of its values.
    fn draft_of(m: &Material, original: Option<String>) -> MaterialDraft {
        MaterialDraft {
            original,
            name: m.name.clone(),
            note: m.note.clone(),
            values: materials::KEYS
                .iter()
                .map(|k| materials::value_of(m, k).unwrap_or_default())
                .collect(),
        }
    }

    /// Starts editing a material of the library. The file is not touched until the material is saved.
    pub fn material_edit(&mut self, name: &str) -> bool {
        self.material_delete_armed = None;
        let Some(m) = self.materials.as_ref().and_then(|l| l.find(name)).cloned() else {
            self.status = Status::Failed(Word::NoMaterialNamed.with(self.lang, &[name.trim()]));
            return false;
        };
        self.material_draft = Some(Self::draft_of(&m, Some(m.name.clone())));
        true
    }

    /// Starts a new material that has the values of one of the library, under a name that the library does not have yet (saving it adds it to the file).
    pub fn material_copy(&mut self, name: &str) -> bool {
        self.material_delete_armed = None;
        let Some(m) = self.materials.as_ref().and_then(|l| l.find(name)).cloned() else {
            self.status = Status::Failed(Word::NoMaterialNamed.with(self.lang, &[name.trim()]));
            return false;
        };
        let base: String = m
            .name
            .chars()
            .take(materials::MAX_NAME_CHARS - 10)
            .collect();
        let taken = |n: &str| self.materials.as_ref().is_some_and(|l| l.find(n).is_some());
        let mut copy = format!("{base} copy");
        let mut k = 2;
        while taken(&copy) {
            copy = format!("{base} copy {k}");
            k += 1;
        }
        let mut d = Self::draft_of(&m, None);
        d.name = copy;
        self.material_draft = Some(d);
        true
    }

    /// Starts a new material with what the boxes of the window say now (the power, the speed, the dot, the overscan, the dithering and the tone curve), to be named and saved.
    pub fn material_new_from_boxes(&mut self) {
        self.material_delete_armed = None;
        let text = |key: Key| self.field(key).text.trim().to_string();
        let on = |b: bool| if b { "on" } else { "off" }.to_string();
        let mut values = vec![String::new(); materials::KEYS.len()];
        let mut put = |key: &str, v: String| {
            if let Some(i) = materials::KEYS.iter().position(|k| *k == key) {
                values[i] = v;
            }
        };
        put("power", text(Key::Power));
        put("speed", text(Key::Feed));
        put("dot", text(Key::DotMm));
        if !self.overscan_auto {
            put("overscan", text(Key::Overscan));
        }
        put("dither", self.kind.word().to_string());
        if self.kind == Kind::Threshold {
            put("threshold", text(Key::Threshold));
        }
        put("gamma", text(Key::Gamma));
        put("contrast", text(Key::Contrast));
        put("brightness", text(Key::Brightness));
        put("invert", on(self.tone_invert));
        put("auto_level", on(self.tone_auto_level));
        self.material_draft = Some(MaterialDraft {
            original: None,
            name: String::new(),
            note: String::new(),
            values,
        });
    }

    pub fn set_draft_name(&mut self, text: String) {
        self.material_delete_armed = None;
        if let Some(d) = self.material_draft.as_mut() {
            d.name = text;
        }
    }

    pub fn set_draft_note(&mut self, text: String) {
        self.material_delete_armed = None;
        if let Some(d) = self.material_draft.as_mut() {
            d.note = text;
        }
    }

    pub fn set_draft_value(&mut self, i: usize, text: String) {
        self.material_delete_armed = None;
        if let Some(v) = self
            .material_draft
            .as_mut()
            .and_then(|d| d.values.get_mut(i))
        {
            *v = text;
        }
    }

    /// Stops editing; nothing was written.
    pub fn material_cancel(&mut self) {
        self.material_draft = None;
    }

    /// The material the draft says, with every value checked against the range of the file: a value out of its range, a name that cannot be written or a note that is too long is an error that
    /// names the key, and nothing is cut down.
    pub fn draft_material(&self) -> Result<Material, String> {
        let d = self
            .material_draft
            .as_ref()
            .ok_or_else(|| Word::NoMaterialEdited.tr(self.lang).to_string())?;
        let mut m = Material {
            name: d.name.trim().to_string(),
            ..Material::default()
        };
        materials::check_name(&m.name)?;
        // what the boxes do not show (whether it was verified and its own limits) stays as the file has it
        if let Some(old) = d
            .original
            .as_deref()
            .and_then(|n| self.materials.as_ref().and_then(|l| l.find(n)))
        {
            m.verified = old.verified;
            m.max_power = old.max_power;
            m.max_speed = old.max_speed;
        }
        materials::set_value(&mut m, "note", &d.note).map_err(|e| format!("note: {e}"))?;
        for (key, text) in materials::KEYS.iter().zip(&d.values) {
            if !text.trim().is_empty() {
                materials::set_value(&mut m, key, text).map_err(|e| format!("{key}: {e}"))?;
            }
        }
        Ok(m)
    }

    /// The file of the library and what it says, read as text: a file that is not UTF-8 text or is too big is not rewritten.
    pub(crate) fn materials_text(&self) -> Result<(PathBuf, String), String> {
        let path = self.materials_path.clone().ok_or_else(|| {
            "there is no library of materials: open one or create one first, it is the file the material is saved in".to_string()
        })?;
        let bytes = read_file_up_to(&path, materials::MAX_FILE_BYTES)?;
        let text = String::from_utf8(bytes).map_err(|_| {
            format!(
                "{}: the library is not UTF-8 text, so it is not rewritten",
                path.display()
            )
        })?;
        Ok((path, text))
    }

    /// Writes the library and reads it again, so that the list of materials is what the file says.
    pub(crate) fn materials_written(&mut self, path: &Path, text: &str) -> Result<(), String> {
        write_atomic(path, text)?;
        let lib = materials::parse(text.strip_prefix('\u{feff}').unwrap_or(text))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if self
            .material
            .as_deref()
            .is_some_and(|m| lib.find(m).is_none())
        {
            self.material = None;
        }
        self.materials = Some(lib);
        Ok(())
    }

    fn try_material_save(&mut self) -> Result<(String, String), String> {
        let original = self
            .material_draft
            .as_ref()
            .ok_or_else(|| Word::NoMaterialEdited.tr(self.lang).to_string())?
            .original
            .clone();
        let m = self.draft_material()?;
        let (path, text) = self.materials_text()?;
        let new = materials::upsert_text(&text, original.as_deref(), &m)?;
        self.materials_written(&path, &new)?;
        if let Some(d) = self.material_draft.as_mut() {
            d.original = Some(m.name.clone());
            d.name = m.name.clone();
        }
        Ok((m.name, name_of(&path)))
    }

    /// Writes the material being edited in the file of the library: its section is rewritten in its place (or added at the end when it is new) and nothing else in the file changes. Every value is
    /// checked first; one that is out of its range, a name that another material has or a file that cannot be read as a library refuses the save and leaves the file as it was.
    pub fn material_save(&mut self) -> bool {
        self.material_delete_armed = None;
        match self.try_material_save() {
            Ok((name, file)) => {
                self.status = Status::MaterialSaved(name, file);
                true
            }
            Err(e) => {
                self.status = Status::Failed(e);
                false
            }
        }
    }

    fn try_material_delete(&mut self, name: &str) -> Result<String, String> {
        let (path, text) = self.materials_text()?;
        let new = materials::remove_text(&text, name)?;
        self.materials_written(&path, &new)?;
        if self
            .material_draft
            .as_ref()
            .and_then(|d| d.original.as_deref())
            .is_some_and(|o| o.trim().eq_ignore_ascii_case(name.trim()))
        {
            self.material_draft = None;
        }
        Ok(name_of(&path))
    }

    /// Removes a material from the file of the library. The first call only asks (the status line says to press Delete again) and returns false; the next call for the same material, with nothing
    /// else done in between, removes its section and nothing else in the file.
    pub fn material_delete(&mut self, name: &str) -> bool {
        let armed = self.material_delete_armed.take();
        let Some(m) = self.materials.as_ref().and_then(|l| l.find(name)).cloned() else {
            self.status = Status::Failed(Word::NoMaterialNamed.with(self.lang, &[name.trim()]));
            return false;
        };
        if armed.as_deref() != Some(m.name.as_str()) {
            self.material_delete_armed = Some(m.name.clone());
            self.status = Status::MaterialDeleteAsk(m.name);
            return false;
        }
        match self.try_material_delete(&m.name) {
            Ok(file) => {
                self.status = Status::MaterialDeleted(m.name, file);
                true
            }
            Err(e) => {
                self.status = Status::Failed(e);
                false
            }
        }
    }

    /// Whether the settings say where the server is (`[server]` of the settings file).
    pub fn server_configured(&self) -> bool {
        self.settings.server.is_configured()
    }

    /// The program that is sent to the server: the one the window works out (or has worked out and not changed since), under the name it would be written with, with the header of the command
    /// line, after the same guards as the export (nothing is sent from a frame that lights the laser and was not confirmed) and the check against the limits of the window and the machine of the settings.
    fn server_program(&mut self) -> Result<(String, String), Status> {
        if self.mode == Mode::Preview {
            return self.opened_program();
        }
        if (self.done.is_none() || self.stale) && !self.compute() {
            return Err(self.status.clone());
        }
        if self.needs_confirmation() {
            return Err(Status::NeedConfirm);
        }
        let done = self.done.as_ref().ok_or(Status::NeedImage)?;
        let head = header(&Header {
            generator: "phoenix-laser",
            version: env!("CARGO_PKG_VERSION"),
            source: done.source.as_ref().map(|(n, h)| (n.as_str(), h.clone())),
            tools: &done.tools,
        });
        let text = format!("{head}{}", done.gcode);
        let mut s = self.settings.clone();
        s.machine.s_max = done.s_max;
        (s.machine.max_power_percent, s.machine.max_speed_mm_min) = self.limits()?;
        server::check_before_send(&text, &s).map_err(Status::Failed)?;
        self.controller_refuses(&text, done.s_max)?;
        let name = self
            .suggested_output_for(Job::ExportGcode)
            .map(|p| name_of(&p))
            .unwrap_or_else(|| "program.nc".to_string());
        Ok((name, text))
    }

    /// The program that was opened to be seen, as it is, for the server: it is sent only when the check of the window passes for exactly the bytes that are open (the same SHA-256), the person ticked
    /// the box that says it is sent as it is, and it passes the check against the limits of the machine of the settings as any other program does. Nothing is added to it and it is never written.
    fn opened_program(&mut self) -> Result<(String, String), Status> {
        if self.program.is_none() {
            return Err(Status::NothingToWrite);
        }
        if self.done.is_none() || self.stale {
            self.compute();
        }
        let program = self.program.as_ref().ok_or(Status::NothingToWrite)?;
        let passes = self
            .check
            .as_ref()
            .is_some_and(|v| v.passes() && v.sha256 == sha256_hex(program.text.as_bytes()));
        if self.stale || !passes || !self.send_opened_confirmed {
            return Err(Status::ServerOpenedRefused);
        }
        let s_max = self.done.as_ref().ok_or(Status::NeedImage)?.s_max;
        let mut s = self.settings.clone();
        s.machine.s_max = s_max;
        (s.machine.max_power_percent, s.machine.max_speed_mm_min) = self.limits()?;
        server::check_before_send(&program.text, &s).map_err(Status::Failed)?;
        self.controller_refuses(&program.text, s_max)?;
        Ok((program.name.clone(), program.text.clone()))
    }

    /// The size of what the work that is open burns (the picture, the drawing or the outline, as the frame takes it), from the same program the window would write.
    fn work_size(&self) -> Result<(f64, f64), Status> {
        let work = match self.framed_mode() {
            Some(Mode::Cut) => self.cut_job()?,
            Some(Mode::Trace) => self.trace_job()?,
            Some(_) => self.engrave_job()?,
            None => return Err(Status::NeedImage),
        };
        let report = preview::analyse(&preview::read(&work.gcode), &preview::Options::default())
            .map_err(Status::Failed)?;
        let (lo, hi) = report
            .burn_bounds
            .ok_or_else(|| Status::Failed(Word::BurnsNothing.tr(self.lang).to_string()))?;
        Ok((hi.0 - lo.0, hi.1 - lo.1))
    }

    /// Puts the size of the work that is open in the boxes of the positioning marks, so that the marks go round exactly what is burnt (rounded up to a hundredth of a millimetre). The rest of the
    /// boxes of the marks are left as they are; the marks are placed from the origin, where the work is placed too.
    pub fn marks_from_job(&mut self) -> bool {
        match self.work_size() {
            Ok((w, h)) => {
                let up = |v: f64| ((v * 100.0).ceil() / 100.0).max(1.0);
                let (w, h) = (up(w), up(h));
                for (key, v) in [(Key::MarksWidth, w), (Key::MarksHeight, h)] {
                    if let Some(i) = self.fields.iter().position(|f| f.key == key) {
                        self.set_field(i, format!("{v}"));
                    }
                }
                self.status = Status::MarksTaken(w, h);
                true
            }
            Err(s) => {
                self.status = s;
                false
            }
        }
    }

    /// Sends the program of the window to the server of the settings and follows the job. The server, the token and the machine come from `[server]` of the settings file (or the variable of the
    /// token); a program that fails the check against the limits, or a machine that an emergency stop holds, is not sent.
    pub fn send_to_server(&mut self) -> bool {
        let Some(client) = self.server_client() else {
            return false;
        };
        self.send_with(|name, gcode| server::Follow::start(&client, name, gcode))
    }

    /// The client of the server of the settings, or `None` with the reason in the status.
    pub(crate) fn server_client(&mut self) -> Option<server::Client> {
        let lang = self.lang;
        let s = self.settings.server.clone();
        let Some(client) =
            server::Client::from_settings(&s, lang).map(|c| c.with_login(self.login.clone()))
        else {
            self.status = Status::Failed(Word::ServerNeeded.tr(lang).to_string());
            return None;
        };
        if !client.has_token() {
            self.status = Status::Failed(Word::TokenEmpty.with(lang, &[server::TOKEN_ENV]));
            return None;
        }
        Some(client)
    }

    /// Reads the file of the macros; a file with one bad line gives no macro at all.
    fn load_macros(&mut self, file: &str) {
        self.macro_list = Vec::new();
        self.macro_note = None;
        self.macros_armed = false;
        if file.is_empty() {
            return;
        }
        let path = Path::new(file);
        let read = crate::pathlist::check_read(path)
            .map_err(|e| e.to_string())
            .and_then(|()| std::fs::metadata(path).map_err(|e| e.to_string()))
            .and_then(|m| {
                if m.len() > crate::macros::MAX_FILE_BYTES {
                    return Err("the file of the macros is too large".to_string());
                }
                std::fs::read_to_string(path).map_err(|e| e.to_string())
            })
            .and_then(|text| crate::macros::parse(&text));
        match read {
            Ok(list) => self.macro_list = list,
            Err(e) => self.macro_note = Some(format!("{file}: {e}")),
        }
    }

    /// Sends a macro to the machine of the server, when the person armed it.
    pub fn send_macro(&mut self, index: usize) -> bool {
        let Some(client) = self.server_client() else {
            return false;
        };
        self.send_macro_with(index, |name, gcode| {
            server::Follow::start(&client, name, gcode)
        })
    }

    /// As `send_macro`, with the follower made by the caller (a server in memory for the tests).
    pub fn send_macro_with(
        &mut self,
        index: usize,
        start: impl FnOnce(&str, &str) -> server::Follow,
    ) -> bool {
        if !self.macros_armed || self.server_active() {
            return false;
        }
        let Some(m) = self.macro_list.get(index) else {
            return false;
        };
        let (name, text) = (m.name.clone(), m.program());
        if let Err(e) = server::check_macro_before_send(&text, &self.settings) {
            self.status = Status::Failed(e);
            return false;
        }
        self.macros_armed = false;
        self.fire_disarm();
        self.server_asked = Some((name.clone(), text.clone()));
        self.server_job_taken_up = false;
        self.server_job = Some(ServerJob(start(&name, &text)));
        self.status = Status::ServerSent(name.clone());
        self.note_in_journal(&name, &text, "auto: macro send asked");
        true
    }

    /// As `send_to_server`, with the follower made by the caller (a server in memory for the tests).
    pub fn send_with(&mut self, start: impl FnOnce(&str, &str) -> server::Follow) -> bool {
        if self.server_active() {
            self.status = Status::Failed(Msg::ServerFollowedAlready.tr(self.lang).to_string());
            return false;
        }
        match self.server_program() {
            Ok((name, text)) => {
                self.fire_disarm();
                self.server_asked = Some((name.clone(), text.clone()));
                self.server_job_taken_up = false;
                self.machine_stop = None;
                self.server_job = Some(ServerJob(start(&name, &text)));
                self.status = Status::ServerSent(name.clone());
                self.note_in_journal(&name, &text, "auto: send asked");
                true
            }
            Err(s) => {
                self.status = s;
                false
            }
        }
    }

    /// What the server waits for a person to authorise: the name of the program, its lines and the hash of the job.
    pub fn server_authorization(&self) -> Option<(String, usize, String)> {
        let snapshot = self.server_job.as_ref()?.0.snapshot();
        let hash = snapshot.authorize?;
        let (name, text) = self.server_asked.as_ref()?;
        Some((name.clone(), text.lines().count(), hash))
    }

    /// The person authorises the job they were shown: the same program is sent again and started with their authorization.
    pub fn server_authorize(&mut self) -> bool {
        let Some((_, _, hash)) = self.server_authorization() else {
            return false;
        };
        let Some((_, shown)) = self.server_asked.clone() else {
            return false;
        };
        if self.server_program().map(|(_, text)| text).ok() != Some(shown) {
            self.server_job = None;
            self.status = Status::Failed(Word::ProgramChanged.tr(self.lang).to_string());
            return false;
        }
        let Some(client) = self.server_client() else {
            return false;
        };
        self.send_with(|name, gcode| server::Follow::start_authorized(&client, name, gcode, &hash))
    }

    /// A job on the server is followed and has not ended.
    pub fn server_active(&self) -> bool {
        self.server_job.as_ref().is_some_and(|j| {
            let s = j.0.snapshot();
            !s.over
        })
    }

    /// A stop was asked for the followed job and nothing says yet that it reached the machine.
    pub fn server_stop_unanswered(&self) -> bool {
        self.server_job
            .as_ref()
            .is_some_and(|j| j.0.snapshot().stop_unanswered)
            || self.machine_stop.as_ref().is_some_and(|m| {
                let s = m.0.snapshot();
                !s.over && s.error.is_some()
            })
    }

    /// A stop was asked for the followed job and the server has not taken it, so it is still being sent: it would be lost with the program.
    pub fn server_stop_pending(&self) -> bool {
        self.server_job.as_ref().is_some_and(|j| j.0.stop_pending())
            || self
                .machine_stop
                .as_ref()
                .is_some_and(|m| !m.0.snapshot().over)
    }

    /// The stop can be asked for: a job is followed, or the settings say where the machine is.
    pub fn server_can_stop(&self) -> bool {
        self.server_active() || self.server_configured()
    }

    /// The stop of the followed job, for a screen that is shown while the window is busy.
    pub fn server_stopper(&self) -> Option<server::StopHandle> {
        self.server_job.as_ref().map(|j| j.0.stopper())
    }

    /// The followed job is held.
    pub fn server_held(&self) -> bool {
        self.server_job
            .as_ref()
            .and_then(|j| j.0.snapshot().info)
            .is_some_and(|i| i.held())
    }

    pub fn server_pause(&self) {
        if let Some(j) = &self.server_job {
            j.0.pause();
        }
    }

    pub fn server_resume(&self) {
        if let Some(j) = &self.server_job {
            j.0.resume();
        }
    }

    /// The emergency stop: of the job that is followed, or else of the machine of the settings, whoever started what it does. It ends at once and the machine is latched until an
    /// administrator releases it.
    pub fn server_stop(&mut self) {
        self.fire_disarm();
        if self.server_active() {
            if let Some(j) = &self.server_job {
                j.0.stop();
            }
            return;
        }
        if !self.server_configured() {
            return;
        }
        if let Some(client) = self.server_client() {
            self.server_stop_with(|| server::MachineStop::start(&client));
        }
    }

    /// As `server_stop` with no job followed, with the stop made by the caller (a server in memory for the tests).
    pub fn server_stop_with(&mut self, start: impl FnOnce() -> server::MachineStop) {
        self.fire_disarm();
        self.machine_stop = Some(MachineStop(start()));
    }

    /// The server and the machine of the settings, as one text.
    fn look_key(&self) -> String {
        let s = &self.settings.server;
        format!("{} {}", s.server_address, s.server_machine)
    }

    /// Asks the server what the machine does and where its jobs go. The answer is read later; nothing changes on the server.
    pub fn server_look(&mut self) {
        let s = self.settings.server.clone();
        let Some(client) = server::Client::from_settings(&s, self.lang)
            .map(|c| c.with_login(self.login.clone()))
            .filter(server::Client::has_token)
        else {
            return;
        };
        self.server_look_with(server::MachineLook::start(&client));
    }

    /// As `server_look`, with the look made by the caller (a server in memory for the tests).
    pub fn server_look_with(&mut self, look: server::MachineLook) {
        self.machine_look = Some((self.look_key(), MachineLook(look)));
    }

    /// Looks at the machine once for each server and machine of the settings.
    pub fn server_look_once(&mut self) {
        let key = self.look_key();
        if self.server_configured() && self.machine_look.as_ref().is_none_or(|l| l.0 != key) {
            self.server_look();
        }
    }

    /// A look was made and the server has not answered it yet.
    pub fn server_look_pending(&self) -> bool {
        self.machine_look
            .as_ref()
            .is_some_and(|l| l.1 .0.answer().is_none())
    }

    /// The answer of the look at the machine of the settings in force.
    fn looked(&self) -> Option<Result<server::MachineInfo, String>> {
        let (key, look) = self.machine_look.as_ref()?;
        (*key == self.look_key()).then(|| look.0.answer()).flatten()
    }

    /// The job the machine was running when it was looked at, when the window does not follow it.
    pub fn server_job_elsewhere(&self) -> Option<String> {
        if self.server_active() {
            return None;
        }
        let id = self.looked()?.ok()?.live_adjust?.job?;
        let known = self
            .server_job
            .as_ref()
            .and_then(|j| j.0.snapshot().info)
            .is_some_and(|i| i.id == id);
        (server::safe_segment(&id) && !known).then_some(id)
    }

    /// Takes up the job the machine was running, so that it is seen, held and stopped from this window.
    pub fn server_attach(&mut self) -> bool {
        if self.server_job_elsewhere().is_none() {
            return false;
        }
        let Some(client) = self.server_client() else {
            return false;
        };
        self.server_attach_with(|id| server::Follow::attach(&client, id))
    }

    /// As `server_attach`, with the follower made by the caller (a server in memory for the tests).
    pub fn server_attach_with(&mut self, start: impl FnOnce(&str) -> server::Follow) -> bool {
        let Some(id) = self.server_job_elsewhere() else {
            return false;
        };
        self.server_asked = None;
        self.server_job_taken_up = true;
        self.machine_stop = None;
        self.server_job = Some(ServerJob(start(&id)));
        true
    }

    /// What the server says of the job that is followed, in the language of the window: its state and how far it is, why the following ended when it did not end with the job, and the latch of the
    /// machine after an emergency stop.
    pub fn server_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(stop) = &self.machine_stop {
            let s = stop.0.snapshot();
            if s.over {
                lines.push(Msg::MachineStopTaken.tr(self.lang).to_string());
            } else if let Some(e) = &s.error {
                lines.push(fill(Msg::ServerError.tr(self.lang), &[e]));
                lines.push(Msg::ServerStopUnanswered.tr(self.lang).to_string());
            }
            if s.latched == Some(true) {
                lines.push(Msg::ServerLatched.tr(self.lang).to_string());
            }
        }
        match self.looked() {
            Some(Ok(machine)) => {
                let target = match machine.to_controller {
                    Some(true) => Msg::ServerTargetReal,
                    Some(false) => Msg::ServerTargetSimulated,
                    None => Msg::ServerTargetUnknown,
                };
                lines.push(target.tr(self.lang).to_string());
            }
            Some(Err(e)) => lines.push(fill(Msg::ServerError.tr(self.lang), &[&e])),
            None => {}
        }
        if let Some(id) = self.server_job_elsewhere() {
            lines.push(fill(Msg::ServerJobElsewhere.tr(self.lang), &[&id]));
        }
        let Some(job) = &self.server_job else {
            return lines;
        };
        let snap = job.0.snapshot();
        match &snap.info {
            Some(i) => lines.push(fill(
                Msg::ServerJob.tr(self.lang),
                &[
                    &i.id,
                    &i.state,
                    &i.percent().to_string(),
                    &i.done.to_string(),
                    &i.total.to_string(),
                ],
            )),
            None if snap.error.is_none() => {
                lines.push(Msg::ServerSending.tr(self.lang).to_string());
            }
            None => {}
        }
        for e in [&snap.error, &snap.order_error].into_iter().flatten() {
            lines.push(fill(Msg::ServerError.tr(self.lang), &[e]));
        }
        if snap.stop_unanswered {
            lines.push(Msg::ServerStopUnanswered.tr(self.lang).to_string());
        }
        if snap.latched == Some(true) {
            lines.push(Msg::ServerLatched.tr(self.lang).to_string());
        }
        lines
    }

    /// Stops following the job (it stays where it is on the server).
    pub fn server_forget(&mut self) {
        self.server_job = None;
    }

    /// Makes a new, empty library of materials in a file that is not there yet (a file that is there is never written over) and loads it.
    pub fn create_materials(&mut self, path: &Path) -> bool {
        use std::io::Write;
        let made = crate::pathlist::check_write(path)
            .map_err(|e| format!("{}: {e}", path.display()))
            .and_then(|()| {
                std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(path)
                    .and_then(|mut f| {
                        f.write_all(b"# A library of materials: one [material NAME] section for each material and way of working.\n")
                    })
                    .map_err(|e| format!("{}: {e}", path.display()))
            });
        match made {
            Ok(()) => self.load_materials(path),
            Err(e) => {
                self.status = Status::Failed(e);
                false
            }
        }
    }

    pub fn set_layer_field(&mut self, row: usize, field: LayerField, text: String) {
        if let Some(r) = self.rows.get_mut(row) {
            if r.fields[field as usize] != text {
                r.fields[field as usize] = text;
                self.mark_stale();
            }
        }
    }

    pub fn set_layer_mode(&mut self, row: usize, mode: LayerMode) {
        if let Some(r) = self.rows.get_mut(row) {
            if r.mode != mode {
                r.mode = mode;
                self.mark_stale();
            }
        }
    }

    pub fn set_layer_cross(&mut self, row: usize, on: bool) {
        if let Some(r) = self.rows.get_mut(row) {
            if r.hatch_cross != on {
                r.hatch_cross = on;
                self.mark_stale();
            }
        }
    }

    /// The air box of a row. The choice is kept with the project.
    pub fn set_layer_air(&mut self, row: usize, on: bool) {
        if let Some(r) = self.rows.get_mut(row) {
            if r.air != on {
                r.air = on;
                r.air_chosen = true;
                self.mark_stale();
            }
        }
    }

    /// The choices of the air boxes, by the name of the layer.
    pub(crate) fn air_choices(&self) -> std::collections::BTreeMap<String, bool> {
        self.rows
            .iter()
            .filter(|r| r.air_chosen)
            .map(|r| (r.key.clone(), r.air))
            .collect()
    }

    /// Puts the choices of a project over the rows of the drawing; a layer that is not named stays as the settings have it.
    pub(crate) fn apply_air_choices(&mut self, choices: &std::collections::BTreeMap<String, bool>) {
        for r in &mut self.rows {
            if let Some(on) = choices.get(&r.key) {
                r.air = *on;
                r.air_chosen = true;
            }
        }
    }

    /// A row asks for air and `air_command` of `[machine]` names no word, so none will be written.
    pub fn air_has_no_word(&self) -> bool {
        self.settings.machine.air_command.is_none()
            && self.rows.iter().any(|r| r.air && r.mode != LayerMode::Skip)
    }

    pub fn set_kerf_side(&mut self, row: usize, side: KerfSide) {
        if let Some(r) = self.rows.get_mut(row) {
            if r.kerf_side != side {
                r.kerf_side = side;
                self.mark_stale();
            }
        }
    }

    /// Works the G-code out for what is chosen (the engraving or the grid), like the command line, and the passes to draw.
    pub fn compute(&mut self) -> bool {
        // a power of the laser that is not a number from 0 to 1000 is refused, whatever is worked out
        if let Err(s) = self.laser_watts() {
            self.status = s;
            return false;
        }
        let made = match self.mode {
            Mode::Engrave => self.engrave_job(),
            Mode::Calibrate => self.calibrate_job(),
            Mode::Cut => self.cut_job(),
            Mode::Focus => self.focus_job(),
            Mode::Frame => self.frame_job(),
            Mode::Preview => self.preview_job(),
            Mode::Trace => self.trace_job(),
            Mode::Text => self.text_job(),
            Mode::Qr => self.qr_job(),
            Mode::Marks => self.marks_job(),
            Mode::Barcode => self.barcode_job(),
        };
        match made {
            Ok(done) => {
                self.warnings = done.notes.clone();
                self.check = if self.mode == Mode::Preview {
                    self.verdict_of(&done.gcode, done.s_max)
                } else {
                    None
                };
                self.report = preview::analyse(
                    &preview::read(&done.gcode),
                    &self.preview_options(done.s_max),
                )
                .ok();
                // an opened program may be in inches, relative or with arcs: it is drawn as the reader of programs understands it
                let (segs, cut) = if self.mode == Mode::Preview {
                    opened_segments(&done.gcode, done.s_max)
                } else {
                    passes_of(
                        &done.gcode,
                        done.s_max,
                        matches!(
                            self.mode,
                            Mode::Cut
                                | Mode::Focus
                                | Mode::Frame
                                | Mode::Preview
                                | Mode::Trace
                                | Mode::Text
                                | Mode::Qr
                                | Mode::Marks
                                | Mode::Barcode
                        ),
                    )
                };
                self.segs = segs;
                self.truncated = cut;
                self.status = Status::Done(done.summary);
                self.done = Some(done);
                self.stale = false;
                true
            }
            Err(s) => {
                self.status = s;
                false
            }
        }
    }

    fn engrave_job(&self) -> Result<Done, Status> {
        let pic = self.picture.as_ref().ok_or(Status::NeedImage)?;
        let width = self.number(Key::WidthMm)?;
        if !(width > 0.0 && width <= 2000.0) {
            return Err(Status::BadValue(Msg::WidthMm));
        }
        let p = self.params()?;
        self.material_ceiling(p.power_percent, p.feed_mm_min)?;
        let method = self.method()?;
        let tone = self.tone()?;
        let w = (width / p.pixel_mm).round().max(1.0) as usize;
        let h = ((w as f64) * pic.gray.h as f64 / pic.gray.w as f64)
            .round()
            .max(1.0) as usize;
        let resized = pic.gray.resize(w, h).map_err(Status::Failed)?;
        let shaded = tone.apply(&resized).map_err(Status::Failed)?;
        let sweep = self.sweep()?;
        let min_power = if self.grayscale {
            Some(self.number(Key::MinPower)?)
        } else {
            None
        };
        let cells = match min_power {
            Some(min) => Cells::grayscale(&shaded, &p, min).map_err(Status::Failed)?,
            None => Cells::of_dots(&dither(&shaded, method), &p),
        };
        let mut e = engrave_cells(&cells, &p, &sweep).map_err(Status::Failed)?;
        // the run-up of a picture is its overscan
        let written = self
            .laser_mode
            .apply(&e.gcode, p.overscan_mm)
            .map_err(Status::Failed)?;
        e.gcode = written.gcode;
        e.seconds += written.extra_seconds;
        Ok(Done {
            gcode: e.gcode,
            source: Some((pic.name.clone(), sha256_hex(&pic.bytes))),
            tools: match min_power {
                Some(min) => format!(
                    "laser, S 0-{} (grayscale {min} to {} %)",
                    p.s_max, p.power_percent
                ),
                None => format!("laser, S 0-{} ({} %)", p.s_max, p.power_percent),
            },
            s_max: p.s_max,
            line_mm: p.pixel_mm,
            summary: Summary::Engraved {
                dots_w: cells.w,
                dots_h: cells.h,
                width_mm: cells.w as f64 * p.pixel_mm,
                height_mm: cells.h as f64 * p.pixel_mm,
                rows: e.rows,
                runs: e.runs,
                burn_mm: e.burn_mm,
                seconds: e.seconds,
            },
            notes: Vec::new(),
        })
    }

    /// The G-code that cuts and engraves the drawing that is open, with the settings of the boxes and of the table of layers.
    fn cut_job(&self) -> Result<Done, Status> {
        let file = self.vector.as_ref().ok_or(Status::NeedVector)?;
        let opts = self.read_options()?;
        let single = parse_drawing(&file.bytes, &file.ext, &opts).map_err(Status::Failed)?;
        let drawing = self.in_grid(single)?;
        let settings = self.vector_settings()?;
        let plan = plan_cut(&drawing, &settings).map_err(Status::Failed)?;
        Ok(Done {
            gcode: plan.gcode,
            source: Some((file.name.clone(), sha256_hex(&file.bytes))),
            tools: format!("laser, S 0-{}, vector layers", settings.machine.s_max),
            s_max: settings.machine.s_max,
            line_mm: 0.1,
            summary: Summary::Cut {
                layers: plan.stats.layers,
                paths: plan.stats.contours,
                cut_mm: plan.stats.cut_mm,
                engrave_mm: plan.stats.engrave_mm,
                travel_mm: plan.stats.travel_mm,
                seconds: plan.stats.seconds,
            },
            notes: plan.warnings,
        })
    }

    /// The outline of the picture that is open, followed with the boxes of its group and the limits of the settings file (`[trace]`), and the settings of the one layer it makes (`trace`):
    /// the power and the speed are the ones of the laser boxes and obey the same limits, and the layer cuts unless the person asked to fill it with lines.
    fn trace_job(&self) -> Result<Done, Status> {
        let pic = self.picture.as_ref().ok_or(Status::NeedImage)?;
        let width = self.number(Key::WidthMm)?;
        if !(width > 0.0 && width <= trace::MAX_WIDTH_MM) {
            return Err(Status::BadValue(Msg::WidthMm));
        }
        let t = TraceSettings {
            threshold: self.whole(Key::TraceThreshold, 0.0, 255.0)? as u8,
            invert: self.trace_invert,
            simplify_mm: self.number(Key::TraceSimplify)?,
            min_area_mm2: self.number(Key::TraceMinArea)?,
            ..self.settings.trace
        };
        t.validate().map_err(Status::Failed)?;
        let drawing = trace::trace(&pic.gray, width, &t, self.settings.read.limits)
            .map_err(Status::Failed)?;
        let feed = self.number(Key::Feed)?;
        // the outline of a picture has no objects of the drawing
        let mut s = self.settings_without_objects();
        s.machine.s_max = self.whole(Key::SMax, 1.0, 100_000.0)?;
        (s.machine.max_power_percent, s.machine.max_speed_mm_min) = self.limits()?;
        s.machine.overscan_mm = if self.overscan_auto {
            overscan_for(feed, self.number(Key::Accel)?).map_err(Status::Failed)?
        } else {
            self.number(Key::Overscan)?
        };
        s.machine.origin = (self.number(Key::OriginX)?, self.number(Key::OriginY)?);
        s.machine.laser_mode = self.laser_mode;
        let mut p = self.settings.params_for(trace::LAYER);
        p.mode = if self.trace_engrave {
            LayerMode::Engrave
        } else {
            LayerMode::Cut
        };
        p.power_percent = self.number(Key::Power)?;
        p.speed_mm_min = feed;
        self.material_ceiling(p.power_percent, p.speed_mm_min)?;
        s.layers = vec![(trace::LAYER.to_string(), p)];
        s.validate().map_err(Status::Failed)?;
        let plan = plan_cut(&drawing, &s).map_err(Status::Failed)?;
        let points: usize = drawing.shapes.iter().map(|d| d.pts.len()).sum();
        Ok(Done {
            gcode: plan.gcode,
            source: Some((pic.name.clone(), sha256_hex(&pic.bytes))),
            tools: format!("laser, S 0-{}, outline of a picture", s.machine.s_max),
            s_max: s.machine.s_max,
            line_mm: 0.1,
            summary: Summary::Traced {
                contours: drawing.shapes.len(),
                points,
                cut_mm: plan.stats.cut_mm,
                engrave_mm: plan.stats.engrave_mm,
                seconds: plan.stats.seconds,
            },
            notes: plan.warnings,
        })
    }

    /// The optical power of the laser at full power (W) that the box holds: `None` while it says 0 (not known), and a box that is not a number from 0 to 1000 is refused.
    pub fn laser_watts(&self) -> Result<Option<f64>, Status> {
        let w = self.number(Key::LaserWatts)?;
        if (0.0..=1000.0).contains(&w) {
            Ok((w > 0.0).then_some(w))
        } else {
            Err(Status::BadValue(Msg::LaserWatts))
        }
    }

    /// What the preview is told about the machine: the acceleration of the box, the speed of the moves with the laser off, the bed of the settings file and the power of the laser.
    fn preview_options(&self, s_max: u32) -> preview::Options {
        let mut o = preview::Options {
            rapid_mm_min: self.settings.machine.rapid_mm_min,
            s_max: Some(s_max),
            bed_mm: self.settings.machine.bed_mm,
            laser_watts: self.laser_watts().ok().flatten(),
            ..preview::Options::default()
        };
        if let Ok(a) = self.number(Key::Accel) {
            if (1.0..=100_000.0).contains(&a) {
                o.accel_mm_s2 = a;
            }
        }
        o
    }

    /// The lines of the preview of the G-code that was worked out or opened: what it does and the notes about what looks dangerous.
    pub fn preview_lines(&self) -> Vec<String> {
        let (Some(r), Some(_)) = (&self.report, &self.done) else {
            return Vec::new();
        };
        let mut lines = vec![preview_line(
            self.lang,
            r.moves,
            r.burn_mm,
            r.travel_mm,
            r.seconds,
        )];
        lines.extend(r.notes.iter().take(8).cloned());
        lines
    }

    /// The energy that the program burns and its mean power, in words, when the power of the laser is known (the box of the laser power is more than 0).
    pub fn energy_line(&self) -> Option<String> {
        let (r, _) = (self.report.as_ref()?, self.done.as_ref()?);
        let watts = self.laser_watts().ok().flatten()?;
        let e = r.energy_j?;
        let w = format!("{watts}");
        Some(match r.mean_power_w {
            Some(mean) => fill(
                Msg::PreviewEnergy.tr(self.lang),
                &[
                    &format!("{e:.1}"),
                    &w,
                    &format!("{mean:.2}"),
                    &preview::clock(r.burn_seconds),
                ],
            ),
            None => fill(Msg::PreviewEnergyNone.tr(self.lang), &[&w]),
        })
    }

    /// How far past the bed the check lets the head go with the laser off (the box of the check), from 0 to the most `verify` allows.
    fn verify_overscan(&self) -> Result<f64, Status> {
        let v = self.number(Key::VerifyOverscan)?;
        if (0.0..=verify::MAX_OVERSCAN_MM).contains(&v) {
            Ok(v)
        } else {
            Err(Status::BadValue(Msg::VerifyOverscan))
        }
    }

    /// The limits the check of a program is made with: the ones of the boxes and the settings file, and the overscan of the box of the check.
    pub(crate) fn verify_limits(&self, s_max: u32) -> Option<verify::Limits> {
        let (max_power, max_speed) = self.limits().ok()?;
        let m = &self.settings.machine;
        Some(verify::Limits {
            s_max,
            max_power_percent: max_power,
            max_speed_mm_min: max_speed,
            bed_mm: m.bed_mm,
            accel_mm_s2: self.preview_options(s_max).accel_mm_s2,
            rapid_mm_min: m.rapid_mm_min,
            overscan_mm: self.verify_overscan().ok()?,
            arc_tolerance_mm: self.settings.verify.arc_tolerance_mm,
        })
    }

    /// What `verify` says about a program, with the limits of the window and the settings file and the overscan of its box.
    pub(crate) fn verdict_of(&self, gcode: &str, s_max: u32) -> Option<verify::Verdict> {
        let l = self.verify_limits(s_max)?;
        verify::verify_with(gcode.as_bytes(), &l, &verify::guard_of(&self.settings)).ok()
    }

    /// The report of the program that was worked out, written to be read before a job in the language of the window (the same report the command `report` writes): the file and its hash, the
    /// moves, the box of the work, the power and the speed against the limits, the energy when the power of the laser is known, the material, the zones, the interlocks and the verdict.
    /// It is kept until anything changes. Returns whether it could be made.
    pub fn make_report(&mut self) -> bool {
        let Some(done) = self.done.clone() else {
            self.status = Status::Failed(Word::NoProgram.tr(self.lang).to_string());
            return false;
        };
        let Some(limits) = self.verify_limits(done.s_max) else {
            self.status = Status::Failed(Word::LimitsInvalid.tr(self.lang).to_string());
            return false;
        };
        // the time is worked out with the acceleration and the rapid speed that the controller lists, where it lists them
        let limits = match self.shop.controller.as_ref() {
            Some((_, dump)) => limits.with_motion(&dump.motion()),
            None => limits,
        };
        let guard = verify::guard_of(&self.settings);
        let mut verdict = match verify::verify_with(done.gcode.as_bytes(), &limits, &guard) {
            Ok(v) => v,
            Err(e) => {
                self.status = Status::Failed(e);
                return false;
            }
        };
        let warns = self.shop.s_max_warns;
        let found = self
            .shop
            .controller
            .as_ref()
            .map(|(_, dump)| verdict.add_controller(dump, &limits, warns));
        let program = preview::read_with(&done.gcode, limits.arc_tolerance_mm);
        let basis = self
            .shop
            .controller
            .as_ref()
            .map(|(_, dump)| crate::report::TimeBasis::of(&program, &limits, &dump.motion()));
        let analysis = match preview::analyse(&program, &self.preview_options(done.s_max)) {
            Ok(a) => a,
            Err(e) => {
                self.status = Status::Failed(e);
                return false;
            }
        };
        let watts = self.laser_watts().ok().flatten();
        let shown = done
            .source
            .as_ref()
            .map_or_else(|| "program".to_string(), |(n, _)| n.clone());
        let material = self.material.as_ref().map(|name| {
            let verified = self
                .materials
                .as_ref()
                .and_then(|l| l.find(name))
                .and_then(|m| m.verified);
            (name.as_str(), verified)
        });
        self.report_text = Some(crate::report::render(
            &crate::report::Input {
                program: &shown,
                verdict: &verdict,
                limits: &limits,
                analysis: &analysis,
                laser_watts: watts,
                material,
                zones: self.settings.zones.len(),
                interlocks: &self.settings.interlocks,
                laser_class: self.settings.machine.laser_class,
                controller: found.as_deref(),
                time: basis.as_ref(),
            },
            self.lang,
        ));
        true
    }

    /// The interlocks as the settings file says them, in one line in the language of the window. They are simulated: nothing here reads a sensor.
    pub fn safety_line(&self) -> String {
        use crate::guard::{AirAssist, Enclosure, Estop};
        let i = &self.settings.interlocks;
        let l = self.lang;
        let estop = match i.estop {
            Estop::Released => Msg::StateReleased,
            Estop::Pressed => Msg::StatePressed,
        };
        let cover = match i.enclosure {
            Enclosure::Unknown => Msg::StateUnknown,
            Enclosure::Closed => Msg::StateClosed,
            Enclosure::Open => Msg::StateOpen,
        };
        let air = match i.air_assist {
            AirAssist::Unknown => Msg::StateUnknown,
            AirAssist::On => Msg::StateOn,
            AirAssist::Off => Msg::StateOff,
        };
        let mut line = fill(
            Msg::SafetyLine.tr(l),
            &[estop.tr(l), cover.tr(l), air.tr(l)],
        );
        // the cooling and the first run are told when they matter
        if i.require_cooling || i.cooling != crate::guard::Cooling::Unknown {
            line.push_str(" | ");
            line.push_str(crate::report::cooling_key(i.cooling).text(l));
        }
        if i.require_first_run && !i.first_run_done {
            line.push_str(" | ");
            line.push_str(crate::report::Key::FirstRunPending.text(l));
        }
        line
    }

    /// The text of the settings file the window was set from, for the frame to read the arrangement of the panels out of it (empty when there is no file, which keeps nothing).
    pub fn layout_source(&self) -> String {
        self.config_path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default()
    }

    /// Keeps the arrangement of the panels in the settings file: only the lines that start with `dock.` are written, every other line stays as it is. Nothing is written when there is no
    /// settings file (the person did not give one) or when the window is only there to be photographed. Returns whether the file was written.
    pub fn save_layout(&mut self, pairs: &[(String, String)], keep_nothing: bool) -> bool {
        if keep_nothing {
            return false;
        }
        let Some(path) = self.config_path.clone() else {
            return false;
        };
        let old = self.layout_source();
        let merged = eh3d_dock::config::replace_block(&old, pairs);
        if merged == old {
            return false;
        }
        // what was changed outside and not yet told stays so: only a file that was as known is marked again
        let untouched = !self.outside.changed(&path);
        match write_atomic(&path, &merged) {
            Ok(()) => {
                if untouched {
                    self.outside.remember(&path);
                }
                true
            }
            Err(e) => {
                self.status = Status::Failed(e);
                false
            }
        }
    }

    /// Whether an interlock that the settings require is not safe, so the line of the interlocks is shown as a problem.
    pub fn safety_problem(&self) -> bool {
        !self.settings.interlocks.problems().is_empty()
    }

    /// The materials of the common database, named in the language of the window (none in a build without it).
    pub fn common_entries(&self) -> Vec<commonmat::Entry> {
        commonmat::entries(self.lang)
    }

    /// The thickness typed for a starting point of the common database, in mm (0 when the laser engraves, which has none).
    fn common_thickness_mm(&self) -> Result<f64, Status> {
        if self.common_what == commonmat::What::Engrave {
            return Ok(0.0);
        }
        self.common_thickness
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0 && *v <= 1000.0)
            .ok_or(Status::BadValue(Msg::CommonMatThickness))
    }

    /// The starting point of the common database for the material, the kind of laser and the thickness chosen, with the power of the laser of the box (the answer is a warning, never a
    /// guess, when the database does not know). `None` while no material is chosen.
    pub fn common_answer(&self) -> Option<Result<commonmat::Answer, Status>> {
        let id = self.common_id.as_deref()?;
        let watts = match self.laser_watts() {
            Ok(Some(w)) => w,
            Ok(None) => return Some(Err(Status::BadValue(Msg::LaserWatts))),
            Err(s) => return Some(Err(s)),
        };
        let thickness = match self.common_thickness_mm() {
            Ok(t) => t,
            Err(s) => return Some(Err(s)),
        };
        Some(Ok(commonmat::lookup(
            id,
            self.common_kind,
            self.common_what,
            watts,
            thickness,
            self.lang,
        )))
    }

    /// Puts the starting point of the common database in the boxes and in the table of layers, like any material of the library. The values are the ones of the database and they are marked
    /// as not verified; the limits still hold when the work is made.
    pub fn use_common_start(&mut self) -> bool {
        let Some(id) = self.common_id.clone() else {
            return false;
        };
        let found = match self.common_answer() {
            Some(Ok(a)) => match a.found {
                Some(f) => f,
                None => {
                    self.status = Status::Failed(a.warning.unwrap_or_default());
                    return false;
                }
            },
            Some(Err(s)) => {
                self.status = s;
                return false;
            }
            None => return false,
        };
        let m = commonmat::as_material(&id, &found);
        self.apply_material_values(&m);
        self.material = Some(id.clone());
        self.mark_stale();
        self.status = Status::MaterialApplied(id);
        true
    }

    /// The lines of the check of the program: whether it passes (with the start of its SHA-256) and, when it fails, what is wrong.
    pub fn check_lines(&self) -> Vec<String> {
        let Some(v) = &self.check else {
            return Vec::new();
        };
        if v.passes() {
            return vec![fill(Msg::VerifyPass.tr(self.lang), &[&v.sha256[..12]])];
        }
        let mut lines = vec![Msg::VerifyFail.tr(self.lang).to_string()];
        lines.extend(v.problems.iter().take(4).cloned());
        lines
    }

    /// The G-code program that is open, counted and checked by the preview.
    fn preview_job(&self) -> Result<Done, Status> {
        let program = self.program.as_ref().ok_or(Status::NeedImage)?;
        let s_max = self.whole(Key::SMax, 1.0, 100_000.0)?;
        self.verify_overscan()?;
        let r = preview::analyse(&preview::read(&program.text), &self.preview_options(s_max))
            .map_err(Status::Failed)?;
        if r.moves == 0 {
            return Err(Status::Failed(format!(
                "{}: the program has no move in the plane",
                program.name
            )));
        }
        Ok(Done {
            gcode: program.text.clone(),
            source: None,
            tools: String::new(),
            s_max,
            line_mm: 0.1,
            summary: Summary::Previewed {
                moves: r.moves,
                burn_mm: r.burn_mm,
                travel_mm: r.travel_mm,
                seconds: r.seconds,
            },
            notes: r.notes,
        })
    }

    /// The work that the frame is made of: the drawing when it was the last thing opened or chosen (or the only thing open), the picture otherwise.
    pub fn framed_mode(&self) -> Option<Mode> {
        match (
            self.work_mode,
            self.picture.is_some(),
            self.vector.is_some(),
        ) {
            (Mode::Trace, true, _) => Some(Mode::Trace),
            (Mode::Cut, _, true) | (_, false, true) => Some(Mode::Cut),
            (_, true, _) => Some(Mode::Engrave),
            _ => None,
        }
    }

    /// The pilot power of the boxes of the frame (a percent), when the box holds a number.
    pub fn pilot_percent(&self) -> Option<f64> {
        self.number(Key::FramePilot).ok()
    }

    /// The frame would turn the laser on and the person has not confirmed it yet: the window asks, and nothing is worked out or written until the answer is yes.
    pub fn needs_confirmation(&self) -> bool {
        self.mode == Mode::Frame
            && !self.pilot_confirmed
            && self.pilot_percent().is_some_and(|p| p > 0.0)
    }

    /// The frame of the work that is open, worked out like `phoenix-laser frame --gcode`: the box of what burns, `margin` wider, traced `laps` times. The laser stays off unless the
    /// pilot power is more than 0 *and* the person has confirmed it (`pilot_confirmed`); the pilot power obeys the cap of `[frame]` and the limit of power, and the frame must fit the bed
    /// of the settings file when it has one.
    fn frame_job(&self) -> Result<Done, Status> {
        let work = match self.framed_mode() {
            Some(Mode::Cut) => self.cut_job()?,
            Some(Mode::Trace) => self.trace_job()?,
            Some(_) => self.engrave_job()?,
            None => return Err(Status::NeedImage),
        };
        let report = preview::analyse(&preview::read(&work.gcode), &preview::Options::default())
            .map_err(Status::Failed)?;
        let (lo, hi) = report
            .burn_bounds
            .or(report.bounds)
            .ok_or_else(|| Status::Failed("the work has no move in the plane".to_string()))?;
        let pilot_requested = self.number(Key::FramePilot)?;
        let feed_mm_min = self.number(Key::FrameFeed)?;
        let laps = self.whole(Key::FrameLaps, 0.0, 1000.0)?;
        let margin_mm = self.number(Key::FrameMargin)?;
        let (max_power, max_speed) = self.limits()?;
        // the laser is not lit unless the person said so, and then only up to the cap and the limit of power
        if pilot_requested > 0.0 && !self.pilot_confirmed {
            return Err(Status::NeedConfirm);
        }
        let max_pilot_percent = self.settings.frame.max_pilot_percent;
        let pilot = safety::pilot_percent(
            pilot_requested,
            self.pilot_confirmed,
            max_power,
            max_pilot_percent,
        )
        .map_err(Status::Failed)?;
        let settings = FrameSettings {
            feed_mm_min,
            laps,
            margin_mm,
            pilot_percent: pilot,
            max_pilot_percent,
        };
        settings.validate(max_power).map_err(Status::Failed)?;
        safety::check_speed("the speed of the frame", settings.feed_mm_min, max_speed)
            .map_err(Status::Failed)?;
        let pilot_s = frame::pilot_value(work.s_max, pilot).map_err(Status::Failed)?;
        let (lo, hi) = frame::grow(lo, hi, settings.margin_mm);
        let gcode = frame::gcode(
            &Frame {
                lo,
                hi,
                feed_mm_min: settings.feed_mm_min,
                laps: settings.laps,
                s_max: work.s_max,
                pilot_s,
            },
            self.settings.machine.bed_mm,
        )
        .map_err(Status::Failed)?;
        let tools = if pilot_s > 0 {
            format!(
                "laser, S 0-{}, frame of the work with a pilot power of S{pilot_s}",
                work.s_max
            )
        } else {
            "laser OFF, frame of the work".to_string()
        };
        Ok(Done {
            gcode,
            source: None,
            tools,
            s_max: work.s_max,
            line_mm: 0.1,
            summary: Summary::Framed {
                width_mm: hi.0 - lo.0,
                height_mm: hi.1 - lo.1,
                laps: settings.laps,
                pilot_percent: pilot,
            },
            notes: work.notes,
        })
    }

    /// The text of the window burnt like `phoenix-laser text`: the boxes of its group are the settings of `[text]`, the lower left corner is the origin of the machine, and the limits of power,
    /// speed and bed hold over it. A letter that the font has not, a text over the limits or work outside of the bed is refused and nothing is made.
    fn text_job(&self) -> Result<Done, Status> {
        let t = TextSettings {
            height_mm: self.number(Key::TextHeight)?,
            max_height_mm: self.number(Key::TextMaxHeight)?,
            spacing_percent: self.number(Key::TextSpacing)?,
            line_spacing_percent: self.number(Key::TextLineSpacing)?,
            power_percent: self.number(Key::TextPower)?,
            speed_mm_min: self.number(Key::TextSpeed)?,
            passes: self.whole(Key::TextPasses, 1.0, 20.0)?,
            max_chars: self.whole(Key::TextMaxChars, 1.0, 5000.0)?,
            mirror: self.text_mirror,
            align: self.text_align,
            max_minutes: self.number(Key::TextMaxMinutes)?,
        };
        let s_max = self.whole(Key::SMax, 1.0, 100_000.0)?;
        let (max_power, max_speed) = self.limits()?;
        let m = text::Machine {
            s_max,
            max_power_percent: max_power,
            max_speed_mm_min: max_speed,
            bed_mm: self.settings.machine.bed_mm,
        };
        let origin = (self.number(Key::OriginX)?, self.number(Key::OriginY)?);
        let (gcode, l) = text::program(&self.words, origin, &t, &m).map_err(Status::Failed)?;
        let gcode = self.in_power_mode(gcode)?;
        Ok(Done {
            gcode,
            source: None,
            tools: format!("laser, S 0-{s_max}, text with a font of strokes"),
            s_max,
            line_mm: 0.1,
            summary: Summary::Texted {
                chars: self.words.chars().count(),
                width_mm: l.width_mm,
                height_mm: l.height_mm,
                strokes: l.strokes.len(),
            },
            notes: Vec::new(),
        })
    }

    /// The QR code of the window burnt like `phoenix-laser qr`: the boxes of its group are the settings of `[qr]`, the level is the one chosen, the lower left corner is the origin of the machine,
    /// and the limits of power, speed and bed hold over it. Data that does not fit, a symbol over a limit or work outside of the bed is refused and nothing is made.
    fn qr_job(&self) -> Result<Done, Status> {
        let q = QrSettings {
            module_mm: self.number(Key::QrModule)?,
            line_mm: self.number(Key::QrLine)?,
            power_percent: self.number(Key::QrPower)?,
            speed_mm_min: self.number(Key::QrSpeed)?,
            passes: self.whole(Key::QrPasses, 1.0, 20.0)?,
            max_bytes: self.whole(Key::QrMaxBytes, 1.0, 78.0)?,
            max_version: self.whole(Key::QrMaxVersion, 1.0, 4.0)?,
            ecc: self.qr_ecc,
            max_size_mm: self.number(Key::QrMaxSize)?,
            max_lines: self.whole(Key::QrMaxLines, 1.0, 1_000_000.0)?,
            invert: self.qr_invert,
            overscan_mm: self.number(Key::QrOverscan)?,
            mirror: self.qr_mirror,
            max_minutes: self.number(Key::QrMaxMinutes)?,
            border_modules: self.whole(Key::QrBorder, 0.0, 8.0)?,
        };
        let s_max = self.whole(Key::SMax, 1.0, 100_000.0)?;
        let (max_power, max_speed) = self.limits()?;
        let m = qr::Machine {
            s_max,
            max_power_percent: max_power,
            max_speed_mm_min: max_speed,
            bed_mm: self.settings.machine.bed_mm,
        };
        let origin = (self.number(Key::OriginX)?, self.number(Key::OriginY)?);
        let (gcode, sym) = qr::program(&self.qr_data, origin, &q, &m).map_err(Status::Failed)?;
        let gcode = self.in_power_mode(gcode)?;
        Ok(Done {
            gcode,
            source: None,
            tools: format!("laser, S 0-{s_max}, QR code filled with lines"),
            s_max,
            line_mm: q.line_mm,
            summary: Summary::QrMade {
                bytes: self.qr_data.len(),
                version: sym.version,
                modules: sym.size,
                side_mm: qr::side_modules(&sym, &q) as f64 * q.module_mm,
            },
            notes: Vec::new(),
        })
    }

    /// Whether the box of the powers of the focus grid holds anything: then the grid is burnt and the box of the single power is not used.
    pub fn focus_powers_given(&self) -> bool {
        !self.field(Key::FocusPowers).text.trim().is_empty()
    }

    /// The Code 128 barcode of the window burnt like `phoenix-laser barcode`: the boxes of its group are the settings of `[barcode]`, the lower left corner is the origin of the machine, and the limits of
    /// power, speed and bed hold over it. Data that is not printable text or is too long, a barcode wider than the limit, a fill of too many moves, a burning that takes too long or work outside of the bed
    /// is refused and nothing is made.
    fn barcode_job(&self) -> Result<Done, Status> {
        let b = BarcodeSettings {
            module_mm: self.number(Key::BarcodeModule)?,
            height_mm: self.number(Key::BarcodeHeight)?,
            line_mm: self.number(Key::BarcodeLine)?,
            power_percent: self.number(Key::BarcodePower)?,
            speed_mm_min: self.number(Key::BarcodeSpeed)?,
            passes: self.whole(Key::BarcodePasses, 1.0, 20.0)?,
            max_chars: self.whole(Key::BarcodeMaxChars, 1.0, 80.0)?,
            max_width_mm: self.number(Key::BarcodeMaxWidth)?,
            max_lines: self.whole(Key::BarcodeMaxLines, 1.0, 1_000_000.0)?,
            max_minutes: self.number(Key::BarcodeMaxMinutes)?,
            mirror: self.barcode_mirror,
        };
        let s_max = self.whole(Key::SMax, 1.0, 100_000.0)?;
        let (max_power, max_speed) = self.limits()?;
        let m = qr::Machine {
            s_max,
            max_power_percent: max_power,
            max_speed_mm_min: max_speed,
            bed_mm: self.settings.machine.bed_mm,
        };
        let origin = (self.number(Key::OriginX)?, self.number(Key::OriginY)?);
        let (gcode, code) =
            barcode::program(&self.barcode_data, origin, &b, &m).map_err(Status::Failed)?;
        let gcode = self.in_power_mode(gcode)?;
        Ok(Done {
            gcode,
            source: None,
            tools: format!("laser, S 0-{s_max}, Code 128 barcode filled with lines"),
            s_max,
            line_mm: b.line_mm,
            summary: Summary::BarcodeMade {
                chars: self.barcode_data.len(),
                set: code.set(),
                width_mm: barcode::width_modules(&code) as f64 * b.module_mm,
                height_mm: b.height_mm,
            },
            notes: Vec::new(),
        })
    }

    /// The positioning marks of the window burnt like `phoenix-laser marks`: the boxes of its group are the settings of `[marks]` and the size of the rectangle, whose lower left corner is the
    /// origin of the machine, and the limits of power, speed and bed hold over them. An arm that is longer than half a side, a power or a speed over the limit or marks outside of the bed are refused
    /// and nothing is made.
    fn marks_job(&self) -> Result<Done, Status> {
        let k = MarksSettings {
            arm_mm: self.number(Key::MarksArm)?,
            margin_mm: self.number(Key::MarksMargin)?,
            power_percent: self.number(Key::MarksPower)?,
            speed_mm_min: self.number(Key::MarksSpeed)?,
            passes: self.whole(Key::MarksPasses, 1.0, 20.0)?,
            centre_cross: self.marks_cross,
        };
        let size = (
            self.number(Key::MarksWidth)?,
            self.number(Key::MarksHeight)?,
        );
        let s_max = self.whole(Key::SMax, 1.0, 100_000.0)?;
        let (max_power, max_speed) = self.limits()?;
        let m = qr::Machine {
            s_max,
            max_power_percent: max_power,
            max_speed_mm_min: max_speed,
            bed_mm: self.settings.machine.bed_mm,
        };
        let origin = (self.number(Key::OriginX)?, self.number(Key::OriginY)?);
        let gcode = frame::marks_program(size, origin, &k, &m).map_err(Status::Failed)?;
        let gcode = self.in_power_mode(gcode)?;
        let strokes = frame::marks_strokes(size, origin, &k)
            .map_err(Status::Failed)?
            .len();
        Ok(Done {
            gcode,
            source: None,
            tools: format!("laser, S 0-{s_max}, positioning marks"),
            s_max,
            line_mm: 0.1,
            summary: Summary::MarksMade {
                width_mm: size.0,
                height_mm: size.1,
                arm_mm: k.arm_mm,
                strokes,
            },
            notes: Vec::new(),
        })
    }

    /// The focus test of the boxes of its group, worked out like `phoenix-laser focus`: its power and its speed obey the limits, and the step of the height has no default. With powers in
    /// the box of the grid it is worked out like `focus --powers`: the lines once for each power, a column for each, and the single power of the test is not used.
    fn focus_job(&self) -> Result<Done, Status> {
        let powers = if self.focus_powers_given() {
            Some(self.list(Key::FocusPowers)?)
        } else {
            None
        };
        let f = FocusSettings {
            z_start_mm: self.number(Key::ZStart)?,
            z_step_mm: self.number(Key::ZStep)?,
            steps: self.whole(Key::FocusLines, 0.0, 1000.0)?,
            length_mm: self.number(Key::FocusLength)?,
            spacing_mm: self.number(Key::FocusSpacing)?,
            feed_mm_min: self.number(Key::FocusFeed)?,
            // the grid has the powers of its box, as the command takes the power of the settings when `--powers` is given
            power_percent: if powers.is_some() {
                self.settings.focus.power_percent
            } else {
                self.number(Key::FocusPower)?
            },
        };
        let s_max = self.whole(Key::SMax, 1.0, 100_000.0)?;
        let (max_power, max_speed) = self.limits()?;
        safety::check_speed("the speed of the focus test", f.feed_mm_min, max_speed)
            .map_err(Status::Failed)?;
        let gcode = match &powers {
            Some(p) => focus_grid(&f, p, s_max, max_power),
            None => focus_test(&f, s_max, max_power),
        }
        .map_err(Status::Failed)?;
        let gcode = self.in_power_mode(gcode)?;
        Ok(Done {
            gcode,
            source: None,
            tools: format!("laser, S 0-{s_max}, focus test (the head moves in Z)"),
            s_max,
            line_mm: 0.1,
            summary: match &powers {
                Some(p) => Summary::FocusGrid {
                    rows: f.steps,
                    powers: p.len(),
                    length_mm: f.length_mm,
                },
                None => Summary::Focused {
                    lines: f.steps,
                    length_mm: f.length_mm,
                },
            },
            notes: vec![Msg::FocusWarning.tr(self.lang).to_string()],
        })
    }

    /// The settings of the grid made from a material, from the boxes of the window checked like the file of settings is.
    fn calibrate_settings(&self) -> Result<CalibrateSettings, Status> {
        let c = CalibrateSettings {
            steps: self.whole(Key::CalSteps, 1.0, calibrate::MAX_CELLS as f64)?,
            spread_percent: self.number(Key::CalSpread)?,
            labels: self.cal_labels,
            label_mm: self.number(Key::CalLabelMm)?,
            min_power_percent: self.number(Key::CalMinPower)?,
            min_feed_mm_min: self.number(Key::CalMinFeed)?,
        };
        c.validate().map_err(Status::Failed)?;
        Ok(c)
    }

    /// The grid: from the two lists, or spread around the power and the speed of a material of the library (a ladder held between the lowest values and the limits, with the figures burnt
    /// next to the squares when the switch is on), the same as `calibrate` does.
    fn calibrate_job(&self) -> Result<Done, Status> {
        let (max_power, max_speed) = self.limits()?;
        let g = Grid {
            s_max: self.whole(Key::SMax, 1.0, 100_000.0)?,
            ..Grid::default()
        };
        let (gcode, squares, with_figures) = if let Some(name) = &self.cal_material {
            let m = self
                .materials
                .as_ref()
                .and_then(|l| l.find(name))
                .ok_or_else(|| Status::Failed(Word::NoMaterialNamed.with(self.lang, &[name])))?;
            // the ladder of a material is held below the ceiling of the material as well, as `calibrate` does
            let max_power = max_power.min(m.max_power.unwrap_or(max_power));
            let max_speed = max_speed.min(m.max_speed.unwrap_or(max_speed));
            let c = self.calibrate_settings()?;
            let centre_power = m
                .power
                .ok_or_else(|| Status::Failed(format!("the material {} has no power", m.name)))?;
            safety::check_power("the power of the material", centre_power, max_power)
                .map_err(Status::Failed)?;
            let centre_feed = m
                .speed
                .ok_or_else(|| Status::Failed(format!("the material {} has no speed", m.name)))?;
            safety::check_speed("the speed of the material", centre_feed, max_speed)
                .map_err(Status::Failed)?;
            let steps = c.steps as usize;
            let powers = ladder(
                centre_power,
                steps,
                c.spread_percent,
                1,
                c.min_power_percent.min(max_power),
                max_power,
            )
            .map_err(Status::Failed)?;
            let feeds = ladder(
                centre_feed,
                steps,
                c.spread_percent,
                0,
                c.min_feed_mm_min.min(max_speed),
                max_speed,
            )
            .map_err(Status::Failed)?;
            let gcode = if c.labels {
                let labels = Labels {
                    height_mm: c.label_mm,
                    power_percent: centre_power,
                    feed_mm_min: centre_feed,
                };
                labelled_grid(&powers, &feeds, &g, &labels).map_err(Status::Failed)?
            } else {
                grid(&powers, &feeds, &g).map_err(Status::Failed)?
            };
            (gcode, powers.len() * feeds.len(), c.labels)
        } else {
            let powers = self.list(Key::Powers)?;
            let feeds = self.list(Key::Feeds)?;
            for p in &powers {
                safety::check_power("a power of the grid", *p, max_power)
                    .map_err(Status::Failed)?;
            }
            for f in &feeds {
                safety::check_speed("a speed of the grid", *f, max_speed)
                    .map_err(Status::Failed)?;
            }
            (
                grid(&powers, &feeds, &g).map_err(Status::Failed)?,
                powers.len() * feeds.len(),
                false,
            )
        };
        let gcode = self.in_power_mode(gcode)?;
        Ok(Done {
            gcode,
            source: None,
            tools: format!(
                "laser, S 0-{}, grid of power against feed{}",
                g.s_max,
                if with_figures { " with figures" } else { "" }
            ),
            s_max: g.s_max,
            line_mm: g.line_spacing_mm,
            summary: Summary::Calibrated { squares },
            notes: Vec::new(),
        })
    }

    /// Writes the G-code with the standard header (the G-code is worked out again first when a setting changed). It is never written over the picture.
    /// Whether the file is one the program keeps its own data in: the library of materials, a book of presets, the journal or the macros.
    pub(crate) fn keeps_in(&self, path: &Path) -> bool {
        let named = [&self.settings.journal.file, &self.settings.macros_file];
        [
            self.materials_path.as_ref(),
            self.presets_pane.book_path.as_ref(),
            self.presets_pane.kept.as_ref(),
        ]
        .into_iter()
        .flatten()
        .any(|p| same_file(p, path))
            || named
                .into_iter()
                .any(|p| !p.is_empty() && same_file(Path::new(p), path))
    }

    pub fn export(&mut self, path: &Path) -> bool {
        // a program that was opened to be seen is not written again
        if self.mode == Mode::Preview {
            self.status = Status::NothingToWrite;
            return false;
        }
        if (self.done.is_none() || self.stale) && !self.compute() {
            return false;
        }
        // a frame that lights the laser is written only with the confirmation of the person, every time
        if self.needs_confirmation() {
            self.status = Status::NeedConfirm;
            return false;
        }
        let inputs = [
            self.picture.as_ref().map(|p| &p.path),
            self.vector.as_ref().map(|v| &v.path),
            self.config_path.as_ref(),
            self.suite.file.as_ref(),
        ];
        if inputs.into_iter().flatten().any(|p| same_file(p, path)) || self.keeps_in(path) {
            self.status = Status::SameFile(path.display().to_string());
            return false;
        }
        let Some(text) = self.program_text() else {
            self.status = Status::NeedImage;
            return false;
        };
        // a program that the check would fail (it leaves the bed, burns in a zone or breaks a limit) is not written, and neither is one when a box that the check needs holds a bad value
        if let Err(status) = self.limits().and(self.verify_overscan()) {
            self.status = status;
            return false;
        }
        let held = self
            .done
            .as_ref()
            .and_then(|done| self.verify_limits(done.s_max));
        let warns = self.shop.s_max_warns;
        let controller = self.shop.controller.as_ref().map(|(_, dump)| (dump, warns));
        if let Some(Err(e)) = held.map(|limits| {
            crate::gate::before_write_with(&text, &limits, &self.settings.zones, controller)
        }) {
            self.status = Status::Failed(e);
            return false;
        }
        if let Some(why) = self.outside.refuse_write(path, self.lang) {
            self.status = Status::Failed(why);
            return false;
        }
        match write_atomic(path, &text) {
            Ok(()) => {
                self.outside.remember(path);
                self.status = Status::Written(name_of(path));
                self.note_in_journal(&path.to_string_lossy(), &text, "auto: written");
                self.pilot_confirmed = false;
                true
            }
            Err(e) => {
                self.status = Status::Failed(e);
                false
            }
        }
    }

    /// The journal of `[journal] auto`: what could not be noted is shown, and the program stays written or sent.
    fn note_in_journal(&mut self, program: &str, text: &str, what: &str) {
        let journal = &self.settings.journal;
        if let Err(e) = crate::journal::auto_note(journal, program, text.as_bytes(), what) {
            self.status = Status::Failed(format!("the journal was not noted: {e}"));
        }
    }

    /// The G-code of the work that was worked out, with its header, as it is written to a file or put into a project.
    pub(crate) fn program_text(&self) -> Option<String> {
        let done = self.done.as_ref()?;
        let head = header(&Header {
            generator: "phoenix-laser",
            version: env!("CARGO_PKG_VERSION"),
            source: done.source.as_ref().map(|(n, h)| (n.as_str(), h.clone())),
            tools: &done.tools,
        });
        Some(format!("{head}{}", done.gcode))
    }

    /// Does what a chosen file is for.
    pub fn run_job(&mut self, job: Job, path: &Path) -> bool {
        match job {
            Job::OpenImage => self.open_dropped(path),
            Job::OpenConfig => {
                let read = self.load_config(path);
                if read {
                    self.suite_chose_settings();
                }
                read
            }
            Job::OpenMaterials => {
                let read = self.load_materials(path);
                if read {
                    self.suite_chose_materials();
                }
                read
            }
            Job::OpenGcode => self.open_gcode(path),
            Job::OpenController => self.load_controller(path),
            Job::MergeMaterials => self.merge_library(path),
            Job::OpenObjects => self.load_objects(path),
            Job::SaveObjects => self.save_objects(path),
            Job::ExportGcode => self.export(path),
            Job::NewMaterials => {
                let made = self.create_materials(path);
                if made {
                    self.suite_chose_materials();
                }
                made
            }
            Job::SuiteOpen => self.suite_open(path),
            Job::SuiteSaveAs => self.suite_save_as(path) != Step::Refused,
            Job::SuiteImport => self.suite_import(path) != Step::Refused,
            Job::SuiteExtract => {
                let branch = self.suite.extract_branch.clone();
                self.suite_extract(&branch, path)
            }
        }
    }

    /// The area the work covers, from the corner of the origin: the passes, or the size the picture will have.
    pub fn bounds(&self) -> Option<((f64, f64), (f64, f64))> {
        if !self.segs.is_empty() {
            let mut min = (f64::INFINITY, f64::INFINITY);
            let mut max = (f64::NEG_INFINITY, f64::NEG_INFINITY);
            for s in &self.segs {
                for (x, y) in [(s.x0, s.y0), (s.x1, s.y1)] {
                    min = (min.0.min(x), min.1.min(y));
                    max = (max.0.max(x), max.1.max(y));
                }
            }
            return Some((min, max));
        }
        let pic = self.picture.as_ref()?;
        let width = self.number(Key::WidthMm).ok()?;
        let origin = (
            self.number(Key::OriginX).ok()?,
            self.number(Key::OriginY).ok()?,
        );
        let height = width * pic.gray.h as f64 / pic.gray.w as f64;
        Some((origin, (origin.0 + width, origin.1 + height)))
    }

    /// Shows everything in a picture of the size given.
    pub fn fit(&mut self, width_px: f64, height_px: f64) {
        if let Some((min, max)) = self.bounds() {
            self.viewport = Viewport::fit(min, max, width_px, height_px, 24.0);
        }
    }

    /// What the pointer is over.
    pub fn cursor_text(&self, x: f64, y: f64) -> String {
        fill(
            Msg::CursorPlain.tr(self.lang),
            &[&format!("{x:.2}"), &format!("{y:.2}")],
        )
    }

    /// The facts about the picture (what the `info` command prints).
    pub fn info_line(&self) -> Option<String> {
        if self.mode == Mode::Preview {
            return None;
        }
        if self.mode == Mode::Cut {
            let v = self.vector.as_ref()?;
            let ((x0, y0), (x1, y1)) = v.drawing.bounds()?;
            return Some(fill(
                Msg::InfoVector.tr(self.lang),
                &[
                    &v.drawing.shapes.len().to_string(),
                    &self.rows.len().to_string(),
                    &format!("{:.1}", x1 - x0),
                    &format!("{:.1}", y1 - y0),
                ],
            ));
        }
        let g = &self.picture.as_ref()?.gray;
        let mean = g.data.iter().map(|&v| u64::from(v)).sum::<u64>() as f64 / g.data.len() as f64;
        Some(fill(
            Msg::InfoImage.tr(self.lang),
            &[&g.w.to_string(), &g.h.to_string(), &format!("{mean:.1}")],
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::from_bytes;
    use crate::raster::engrave;

    #[test]
    fn the_files_the_window_opens_are_told_apart_from_the_ones_of_the_attachments() {
        for own in [
            "a.cfg", "a.eh3d", "a.SVG", "a.dxf", "a.lbrn2", "a.png", "a.pgm", "a.nc", "a.gcode",
        ] {
            assert!(opens_file(Path::new(own)), "{own}");
        }
        for other in ["sheet.pdf", "notes.txt", "table.csv", "noextension"] {
            assert!(!opens_file(Path::new(other)), "{other}");
        }
    }
    use std::fs;

    /// Four rows of eight dots: the left half black, the right half white.
    const PICTURE: &str = "P2\n8 4\n255\n0 0 0 0 255 255 255 255\n0 0 0 0 255 255 255 255\n0 0 0 0 255 255 255 255\n0 0 0 0 255 255 255 255\n";

    /// A folder of its own for each test, removed at the end.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(tag: &str) -> Scratch {
            let dir = std::env::temp_dir()
                .join(format!("eh3d-laser-window-{}-{tag}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }

        fn write(&self, name: &str, text: &str) -> PathBuf {
            let p = self.0.join(name);
            fs::write(&p, text).unwrap();
            p
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn set(w: &mut Window, key: Key, text: &str) {
        let i = w.fields.iter().position(|f| f.key == key).unwrap();
        w.set_field(i, text.to_string());
    }

    /// A window with the picture open, a width of 0.8 mm (eight dots) and the threshold kind of dots.
    fn ready(tag: &str) -> (Scratch, Window) {
        let s = Scratch::new(tag);
        let p = s.write("pic.pgm", PICTURE);
        let mut w = Window::new(Lang::En);
        assert!(w.open_image(&p));
        set(&mut w, Key::WidthMm, "0.8");
        w.set_kind(Kind::Threshold);
        (s, w)
    }

    #[test]
    fn opening_a_picture_keeps_its_bytes_and_says_its_size() {
        let s = Scratch::new("open");
        let p = s.write("pic.pgm", PICTURE);
        let mut w = Window::new(Lang::En);
        assert!(w.open_image(&p));
        assert_eq!(w.picture_name().as_deref(), Some("pic.pgm"));
        assert_eq!(w.picture.as_ref().unwrap().bytes, PICTURE.as_bytes());
        assert!(w.status.text(Lang::En).contains("pic.pgm: 8 x 4 pixels"));
        assert!(w.has_work());
        assert_eq!(
            w.info_line().as_deref(),
            Some("8 x 4 pixels, mean grey 127.5 of 255")
        );
    }

    #[test]
    fn a_file_that_is_not_a_picture_is_refused_with_its_name() {
        let s = Scratch::new("bad");
        let p = s.write("notes.png", "this is not a picture");
        let mut w = Window::new(Lang::En);
        assert!(!w.open_image(&p));
        assert!(w.picture.is_none());
        assert!(w.status.is_problem());
        assert!(w.status.text(Lang::En).contains("notes.png"));
        assert!(!w.open_dropped(Path::new("/no/such/folder/pic.png")));
    }

    #[test]
    fn the_window_engraves_like_the_command_line() {
        let (_s, mut w) = ready("same");
        assert!(w.compute());
        let img = from_bytes(PICTURE.as_bytes()).unwrap();
        let dots = dither(&img.resize(8, 4).unwrap(), Method::Threshold(128));
        let expected = engrave(&dots, &Params::default()).unwrap();
        let done = w.done.as_ref().unwrap();
        assert_eq!(done.gcode, expected.gcode);
        assert_eq!(
            done.summary,
            Summary::Engraved {
                dots_w: 8,
                dots_h: 4,
                width_mm: 0.8,
                height_mm: 0.4,
                rows: expected.rows,
                runs: expected.runs,
                burn_mm: expected.burn_mm,
                seconds: expected.seconds,
            }
        );
        assert_eq!((expected.rows, expected.runs), (4, 4));
        assert!(!w.stale);
    }

    #[test]
    fn the_passes_drawn_are_the_ones_of_the_gcode() {
        let (_s, mut w) = ready("passes");
        assert!(w.compute());
        let burning = w.segs.iter().filter(|s| s.burn).count();
        let travelling = w.segs.iter().filter(|s| !s.burn).count();
        assert_eq!(burning, 4);
        assert!(travelling >= 4);
        // half of the full power
        assert!(w
            .segs
            .iter()
            .filter(|s| s.burn)
            .all(|s| (s.level - 0.5).abs() < 1e-9));
        assert!(!w.truncated);
        let ((x0, _), (x1, _)) = w.bounds().unwrap();
        assert!(x0 < 0.0 && x1 > 0.8, "the overscan runs past the work");
    }

    #[test]
    fn a_pass_burns_only_where_the_power_is_on() {
        let gcode = "G21\nM4 S0\nG0 X0 Y1\nG1 X5 S0\nG1 X8 S500\nG1 X10 S0\n";
        let (segs, cut) = passes(gcode, 1000);
        assert!(!cut);
        assert_eq!(segs.len(), 3);
        assert!(!segs[0].burn && segs[1].burn && !segs[2].burn);
        assert_eq!((segs[1].x0, segs[1].x1, segs[1].y0), (5.0, 8.0, 1.0));
        assert_eq!(segs[1].level, 0.5);
    }

    #[test]
    fn comments_and_words_that_are_not_numbers_are_left_out_of_the_picture() {
        let (segs, _) = passes("; header\n(a note)\nG1 Xabc\nG1 X1 Sxyz\nF3000\n", 1000);
        assert_eq!(segs.len(), 1);
        assert!(!segs[0].burn);
    }

    #[test]
    fn a_huge_gcode_is_cut_short_for_the_picture() {
        let mut text = String::from("G0 X0 Y0\n");
        for k in 1..=(MAX_SEGMENTS + 5) {
            text.push_str(&format!("G1 X{k} S0\n"));
        }
        let (segs, cut) = passes(&text, 1000);
        assert!(cut);
        assert_eq!(segs.len(), MAX_SEGMENTS);
    }

    #[test]
    fn the_colours_go_from_dark_red_to_yellow() {
        let (low, high) = (fire(0.0), fire(1.0));
        assert!(low[0] > low[1] && low[0] > low[2], "the lowest is red");
        assert!(high[1] > low[1], "the highest is lighter");
        assert_eq!(fire(f64::NAN), fire(0.0));
        assert_eq!(fire(-4.0), fire(0.0));
        assert_eq!(fire(9.0), fire(1.0));
    }

    #[test]
    fn a_setting_that_changes_after_the_work_makes_it_stale() {
        let (_s, mut w) = ready("stale");
        assert!(w.compute());
        set(&mut w, Key::Power, "70");
        assert!(w.stale);
        assert!(w.compute());
        assert!(!w.stale);
        w.set_kind(Kind::Atkinson);
        assert!(w.stale);
        assert!(w.compute());
        w.set_overscan_auto(true);
        assert!(w.stale);
        assert!(w.compute());
        w.set_mode(Mode::Calibrate);
        assert!(w.stale);
    }

    #[test]
    fn the_automatic_run_up_of_constant_power_comes_from_the_speed_and_not_from_the_hidden_box() {
        let program = "G21\nG90\nM4 S0\nG0 X10 Y10\nG1 X20 Y10 S300 F3000\nM5\nM2\n";
        let mut w = Window::new(Lang::En);
        w.set_laser_mode(LaserMode::Constant);
        set(&mut w, Key::Overscan, "0");
        // constant power without a run-up is refused: nothing may come from the box unless it is read
        assert!(w.in_power_mode(program.to_string()).is_err());
        set(
            &mut w,
            Key::Overscan,
            &overscan_for(3000.0, 1000.0).unwrap().to_string(),
        );
        let typed = w.in_power_mode(program.to_string()).unwrap();
        set(&mut w, Key::Overscan, "0");
        w.set_overscan_auto(true);
        let worked_out = w.in_power_mode(program.to_string()).unwrap();
        assert_eq!(worked_out, typed);
    }

    #[test]
    fn the_overscan_can_be_worked_out_from_the_acceleration() {
        let (_s, mut w) = ready("auto");
        w.set_overscan_auto(true);
        let p = w.params().unwrap();
        assert_eq!(p.overscan_mm, overscan_for(3000.0, 1000.0).unwrap());
        set(&mut w, Key::Accel, "0");
        assert!(matches!(w.params().unwrap_err(), Status::Failed(_)));
    }

    #[test]
    fn the_settings_are_checked_like_the_command_line_checks_them() {
        let mut w = Window::new(Lang::En);
        assert!(w.params().is_ok());
        set(&mut w, Key::Power, "150");
        assert!(matches!(w.params().unwrap_err(), Status::Failed(_)));
        set(&mut w, Key::Power, "50");
        set(&mut w, Key::SMax, "0");
        assert_eq!(w.params().unwrap_err(), Status::BadValue(Msg::SMax));
        set(&mut w, Key::SMax, "1000.5");
        assert_eq!(w.params().unwrap_err(), Status::BadValue(Msg::SMax));
        set(&mut w, Key::SMax, "1000");
        set(&mut w, Key::Feed, "fast");
        assert_eq!(w.params().unwrap_err(), Status::BadValue(Msg::Feed));
    }

    #[test]
    fn the_threshold_is_held_between_0_and_255() {
        let mut w = Window::new(Lang::En);
        w.set_kind(Kind::Threshold);
        set(&mut w, Key::Threshold, "999");
        assert_eq!(w.method().unwrap(), Method::Threshold(255));
        set(&mut w, Key::Threshold, "-4");
        assert_eq!(w.method().unwrap(), Method::Threshold(0));
        set(&mut w, Key::Threshold, "dark");
        assert_eq!(w.method().unwrap_err(), Status::BadValue(Msg::Threshold));
        w.set_kind(Kind::Atkinson);
        assert_eq!(w.method().unwrap(), Method::Atkinson);
    }

    #[test]
    fn engraving_needs_a_picture_and_a_sensible_width() {
        let mut w = Window::new(Lang::En);
        assert!(!w.compute());
        assert_eq!(w.status, Status::NeedImage);
        let (_s, mut w) = ready("width");
        set(&mut w, Key::WidthMm, "0");
        assert!(!w.compute());
        assert_eq!(w.status, Status::BadValue(Msg::WidthMm));
        set(&mut w, Key::WidthMm, "5000");
        assert!(!w.compute());
        assert_eq!(w.status, Status::BadValue(Msg::WidthMm));
    }

    #[test]
    fn a_picture_that_would_need_too_many_dots_is_refused_by_the_reader() {
        let (_s, mut w) = ready("toomany");
        set(&mut w, Key::WidthMm, "2000");
        set(&mut w, Key::DotMm, "0.01");
        assert!(!w.compute());
        assert!(matches!(w.status, Status::Failed(_)));
    }

    #[test]
    fn the_calibration_grid_is_the_one_of_the_command_line() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Calibrate);
        assert!(w.can_compute());
        assert!(w.compute());
        let expected = grid(
            &[20.0, 40.0, 60.0, 80.0],
            &[1000.0, 2000.0, 3000.0],
            &Grid::default(),
        )
        .unwrap();
        assert_eq!(w.done.as_ref().unwrap().gcode, expected);
        assert_eq!(
            w.done.as_ref().unwrap().summary,
            Summary::Calibrated { squares: 12 }
        );
        assert!(w.segs.iter().filter(|s| s.burn).count() >= 12 * 80);
        // the squares of higher power are lighter
        let levels: Vec<f64> = w.segs.iter().filter(|s| s.burn).map(|s| s.level).collect();
        assert!(levels.iter().any(|&l| (l - 0.2).abs() < 1e-9));
        assert!(levels.iter().any(|&l| (l - 0.8).abs() < 1e-9));
    }

    #[test]
    fn a_calibration_with_a_list_that_is_not_numbers_says_which_one() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Calibrate);
        set(&mut w, Key::Feeds, "1000,,3000");
        assert!(!w.compute());
        assert_eq!(w.status, Status::BadValue(Msg::Feeds));
        set(&mut w, Key::Feeds, "1000");
        set(&mut w, Key::Powers, "20,x");
        assert!(!w.compute());
        assert_eq!(w.status, Status::BadValue(Msg::Powers));
        set(&mut w, Key::Powers, "200");
        assert!(!w.compute());
        assert!(matches!(w.status, Status::Failed(_)));
    }

    #[test]
    fn the_exported_file_has_the_header_of_the_command_line() {
        let (s, mut w) = ready("export");
        let out = s.0.join("pic.nc");
        assert!(w.export(&out));
        let text = fs::read_to_string(&out).unwrap();
        assert!(text.starts_with("; generator: phoenix-laser "));
        assert!(text.contains("; units: mm (G21)\n"));
        let hash = sha256_hex(PICTURE.as_bytes());
        assert!(text.contains(&format!("; source: pic.pgm sha256:{hash}\n")));
        assert!(text.contains("; tools: laser, S 0-1000 (50 %)\n"));
        assert!(text.ends_with("M5\nM2\n"));
        assert!(!s.0.join("pic.nc.tmp").exists());
        assert!(w.status.text(Lang::En).contains("pic.nc"));
    }

    #[test]
    fn the_grid_is_written_with_no_source() {
        let s = Scratch::new("gridfile");
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Calibrate);
        let out = s.0.join("grid.nc");
        assert!(w.export(&out));
        let text = fs::read_to_string(&out).unwrap();
        assert!(text.contains("; source: none\n"));
        assert!(text.contains("grid of power against feed"));
    }

    #[test]
    fn exporting_works_the_gcode_out_again_when_a_setting_changed() {
        let (s, mut w) = ready("again");
        assert!(w.compute());
        set(&mut w, Key::Power, "100");
        assert!(w.export(&s.0.join("hot.nc")));
        assert!(!w.stale);
        assert!(fs::read_to_string(s.0.join("hot.nc"))
            .unwrap()
            .contains("S1000"));
    }

    #[test]
    fn the_picture_is_never_written_over() {
        let (s, mut w) = ready("overpic");
        let picture = s.0.join("pic.pgm");
        assert!(!w.export(&picture));
        assert!(matches!(w.status, Status::SameFile(_)));
        assert_eq!(fs::read_to_string(&picture).unwrap(), PICTURE);
    }

    #[test]
    fn nothing_is_written_when_there_is_nothing_to_engrave() {
        let s = Scratch::new("nothing");
        let mut w = Window::new(Lang::En);
        assert!(!w.export(&s.0.join("x.nc")));
        assert!(!s.0.join("x.nc").exists());
    }

    #[test]
    fn the_name_offered_follows_the_picture() {
        let (s, mut w) = ready("name");
        assert_eq!(
            w.suggested_output_for(Job::ExportGcode),
            Some(s.0.join("pic.nc"))
        );
        assert_eq!(w.suggested_output_for(Job::OpenImage), None);
        assert_eq!(w.work_folder(), Some(s.0.clone()));
        w.set_mode(Mode::Calibrate);
        assert_eq!(
            w.suggested_output_for(Job::ExportGcode),
            Some(PathBuf::from("calibration.nc"))
        );
    }

    #[test]
    fn the_picture_fits_the_work_before_and_after_it_is_worked_out() {
        let (_s, mut w) = ready("fit");
        // before: the size the picture will have
        assert_eq!(w.bounds(), Some(((0.0, 0.0), (0.8, 0.4))));
        w.fit(800.0, 600.0);
        let (x, y) = w.viewport.to_screen(0.4, 0.2, 800.0, 600.0);
        assert!((x - 400.0).abs() < 1e-6 && (y - 300.0).abs() < 1e-6);
        assert!(w.compute());
        assert!(w.bounds().is_some());
        assert!(Window::new(Lang::En).bounds().is_none());
    }

    #[test]
    fn a_new_picture_drops_the_work_made_from_the_old_one() {
        let (s, mut w) = ready("newpic");
        assert!(w.compute());
        let other = s.write("other.pgm", PICTURE);
        assert!(w.open_image(&other));
        assert!(w.done.is_none() && w.segs.is_empty());
        assert_eq!(w.picture_name().as_deref(), Some("other.pgm"));
    }

    #[test]
    fn the_status_speaks_the_language_chosen() {
        let s = Status::Written("a.nc".into());
        assert_eq!(s.text(Lang::En), "Written: a.nc");
        assert_eq!(s.text(Lang::Es), "Escrito: a.nc");
        assert!(Status::BadValue(Msg::Feed)
            .text(Lang::De)
            .contains("Vorschub"));
        let done = Status::Done(Summary::Calibrated { squares: 6 });
        assert_eq!(done.text(Lang::En), "6 squares of the grid");
        assert_eq!(done.text(Lang::Pt), "6 quadrados da grelha");
    }

    /// A square of 20 mm drawn in red and a circle of radius 3 drawn in blue (one user unit is one mm).
    const DRAWING: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm" viewBox="0 0 20 20"><rect x="0" y="0" width="20" height="20" stroke="#ff0000" fill="none"/><circle cx="10" cy="10" r="3" stroke="#0000ff" fill="none"/></svg>"##;

    /// A window with the drawing open.
    fn drawn(tag: &str) -> (Scratch, Window, PathBuf) {
        let s = Scratch::new(tag);
        let p = s.write("part.svg", DRAWING);
        let mut w = Window::new(Lang::En);
        assert!(w.open_vector(&p));
        (s, w, p)
    }

    fn cut_summary(w: &Window) -> (usize, usize, f64, f64) {
        match w.done.as_ref().unwrap().summary {
            Summary::Cut {
                layers,
                paths,
                cut_mm,
                engrave_mm,
                ..
            } => (layers, paths, cut_mm, engrave_mm),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn opening_a_drawing_builds_the_table_of_layers_and_switches_to_cutting() {
        let (_s, w, _p) = drawn("vec-open");
        assert_eq!(w.mode, Mode::Cut);
        assert_eq!(
            w.status,
            Status::VectorOpened {
                name: "part.svg".into(),
                shapes: 2,
                layers: 2
            }
        );
        let keys: Vec<&str> = w.rows.iter().map(|r| r.key.as_str()).collect();
        assert_eq!(keys, vec!["#ff0000", "#0000ff"]);
        // the defaults of a layer
        assert_eq!(w.rows[0].mode, LayerMode::Cut);
        assert_eq!(w.rows[0].fields[LayerField::Power as usize], "50");
        assert_eq!(w.rows[0].fields[LayerField::Speed as usize], "600");
        assert_eq!(w.rows[0].fields[LayerField::Passes as usize], "1");
        assert!(w.can_compute() && w.has_work());
        assert_eq!(w.current_name().as_deref(), Some("part.svg"));
        // 2 shapes in 2 layers, 20 x 20 mm
        assert_eq!(w.info_line().unwrap(), "2 shapes, 2 layers, 20.0 x 20.0 mm");
    }

    #[test]
    fn the_drawing_is_cut_with_the_settings_of_its_table() {
        let (_s, mut w, _p) = drawn("vec-cut");
        assert!(w.compute());
        let (layers, paths, cut_mm, engrave_mm) = cut_summary(&w);
        assert_eq!((layers, paths), (2, 2));
        assert_eq!(engrave_mm, 0.0);
        // the square is 80 mm; the circle has a perimeter of 18.85 mm and its flattened form a little less
        assert!(cut_mm > 98.7 && cut_mm < 98.86, "{cut_mm}");
        // both layers are cut (the blue one first: same order, lower name), the passes of the picture are there
        let g = &w.done.as_ref().unwrap().gcode;
        let first_layer = g.lines().find(|l| l.starts_with("; layer")).unwrap();
        assert!(
            first_layer.starts_with("; layer #0000ff: cut, 50 %, 600 mm/min"),
            "{first_layer}"
        );
        assert!(w.segs.iter().any(|s| s.burn) && w.segs.iter().any(|s| !s.burn));
        assert!(!w.stale);
        // a layer that is skipped is not cut: only the square is left, 80 mm
        w.set_layer_mode(1, LayerMode::Skip);
        assert!(w.stale);
        assert!(w.compute());
        assert_eq!(cut_summary(&w), (1, 1, 80.0, 0.0));
    }

    #[test]
    fn the_beam_width_of_a_layer_moves_the_cut_outwards() {
        let (_s, mut w, _p) = drawn("vec-kerf");
        w.set_layer_mode(1, LayerMode::Skip);
        w.set_layer_field(0, LayerField::Kerf, "0.2".into());
        w.set_kerf_side(0, KerfSide::Outside);
        assert!(w.compute());
        let ((x0, y0), (x1, y1)) = w.bounds().unwrap();
        assert!(
            (x0 + 0.1).abs() < 1e-9 && (y0 + 0.1).abs() < 1e-9,
            "{x0} {y0}"
        );
        assert!(
            (x1 - 20.1).abs() < 1e-9 && (y1 - 20.1).abs() < 1e-9,
            "{x1} {y1}"
        );
    }

    #[test]
    fn a_box_of_the_table_that_is_not_valid_says_which() {
        let (_s, mut w, _p) = drawn("vec-bad");
        let try_value = |w: &mut Window, f: LayerField, text: &str| {
            w.set_layer_field(0, f, text.into());
            let ok = w.compute();
            let status = w.status.clone();
            w.set_layer_field(0, f, "1".into());
            (ok, status)
        };
        assert_eq!(
            try_value(&mut w, LayerField::Power, "0"),
            (
                false,
                Status::Failed("layer #ff0000: power is 0: it must be from 0.001 to 100".into())
            )
        );
        assert_eq!(
            try_value(&mut w, LayerField::Speed, "abc"),
            (false, Status::BadValue(Msg::LayerSpeed))
        );
        assert_eq!(
            try_value(&mut w, LayerField::Passes, "1.5"),
            (false, Status::BadValue(Msg::Passes))
        );
        assert_eq!(
            try_value(&mut w, LayerField::Tabs, "-1"),
            (false, Status::BadValue(Msg::Tabs))
        );
        assert_eq!(
            try_value(&mut w, LayerField::HatchAngle, "x"),
            (false, Status::BadValue(Msg::HatchAngle))
        );
        // a box of the window that is not a number
        set(&mut w, Key::Dpi, "abc");
        assert!(!w.compute());
        assert_eq!(w.status, Status::BadValue(Msg::Dpi));
        set(&mut w, Key::Dpi, "96");
        set(&mut w, Key::SMax, "0");
        assert!(!w.compute());
        assert_eq!(w.status, Status::BadValue(Msg::SMax));
        // all the layers skipped: there is nothing to cut
        set(&mut w, Key::SMax, "1000");
        w.set_layer_mode(0, LayerMode::Skip);
        w.set_layer_mode(1, LayerMode::Skip);
        assert!(!w.compute());
        assert!(w.status.is_problem());
    }

    #[test]
    fn the_drawing_is_exported_with_the_header_of_the_picture_and_never_over_the_input() {
        let (s, mut w, p) = drawn("vec-export");
        let out = s.0.join("part.nc");
        assert_eq!(w.suggested_output_for(Job::ExportGcode), Some(out.clone()));
        assert!(w.export(&out));
        let text = fs::read_to_string(&out).unwrap();
        assert!(text.starts_with("; generator: phoenix-laser "));
        assert!(text.contains(&format!(
            "; source: part.svg sha256:{}\n",
            sha256_hex(DRAWING.as_bytes())
        )));
        assert!(text.ends_with("M5\nM2\n"));
        crate::cut::verify_gcode(&text, 1000, None).unwrap();
        // never over the drawing
        assert!(!w.export(&p));
        assert!(matches!(w.status, Status::SameFile(_)));
        assert_eq!(fs::read_to_string(&p).unwrap(), DRAWING);
        // nor over the settings file that was read
        let cfg = s.write("a.cfg", "[machine]\ns_max = 1000\n");
        assert!(w.load_config(&cfg));
        assert!(!w.export(&cfg));
        assert!(matches!(w.status, Status::SameFile(_)));
        assert_eq!(
            fs::read_to_string(&cfg).unwrap(),
            "[machine]\ns_max = 1000\n"
        );
    }

    #[test]
    fn a_file_of_settings_fills_the_boxes_and_the_table() {
        let (s, mut w, _p) = drawn("vec-config");
        let cfg = s.write(
            "a.cfg",
            "[machine]\ns_max = 255\noverscan_mm = 1.5\n[read]\ndpi = 72\n[layer #ff0000]\npower = 80\nmode = engrave\n",
        );
        assert!(w.load_config(&cfg));
        assert_eq!(w.status, Status::ConfigLoaded("a.cfg".into()));
        let field = |w: &Window, k: Key| w.fields.iter().find(|f| f.key == k).unwrap().text.clone();
        assert_eq!(field(&w, Key::SMax), "255");
        assert_eq!(field(&w, Key::Overscan), "1.5");
        assert_eq!(field(&w, Key::Dpi), "72");
        assert_eq!(w.rows[0].mode, LayerMode::Engrave);
        assert_eq!(w.rows[0].fields[LayerField::Power as usize], "80");
        assert_eq!(w.rows[1].mode, LayerMode::Cut);
        assert_eq!(w.rows[1].fields[LayerField::Power as usize], "50");
        // the engraving of the square: lines 0.1 apart across 20 mm are 200 lines of 20 mm; the circle is cut
        assert!(w.compute());
        let (layers, _, cut_mm, engrave_mm) = cut_summary(&w);
        assert_eq!(layers, 2);
        assert!((engrave_mm - 4000.0).abs() < 1e-6, "{engrave_mm}");
        assert!(cut_mm > 18.7 && cut_mm < 18.86, "{cut_mm}");
        // 80 % of 255 is 204 and 50 % is 127.5, which is written as 127
        let g = &w.done.as_ref().unwrap().gcode;
        assert!(g.contains(" S204\n") && g.contains(" S127\n"));
        assert!(!g.contains("S1000"));
    }

    #[test]
    fn a_file_of_settings_with_a_mistake_changes_nothing() {
        let (s, mut w, _p) = drawn("vec-config-bad");
        let cfg = s.write("b.cfg", "[machine]\ns_max = 255\n[defaults]\npower = 500\n");
        assert!(!w.load_config(&cfg));
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("power") && e.contains("b.cfg"))
        );
        let smax = w
            .fields
            .iter()
            .find(|f| f.key == Key::SMax)
            .unwrap()
            .text
            .clone();
        assert_eq!(smax, "1000");
        assert!(w.config_path.is_none());
        assert!(!w.load_config(&s.0.join("missing.cfg")));
    }

    #[test]
    fn a_dropped_file_is_opened_by_what_it_is() {
        let s = Scratch::new("vec-drop");
        let svg = s.write("part.svg", DRAWING);
        let pgm = s.write("pic.pgm", PICTURE);
        let txt = s.write("notes.txt", "hello");
        let mut w = Window::new(Lang::En);
        assert!(w.open_dropped(&svg));
        assert_eq!(w.mode, Mode::Cut);
        // a file that is not one of the four kinds leaves everything as it is
        assert!(!w.open_dropped(&txt));
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("notes.txt")));
        assert_eq!(w.mode, Mode::Cut);
        assert_eq!(w.rows.len(), 2);
        // a picture takes the program back to engraving
        assert!(w.open_dropped(&pgm));
        assert_eq!(w.mode, Mode::Engrave);
        assert!(
            w.vector.is_some(),
            "the drawing stays open for when the person comes back to cutting"
        );
        assert!(w.can_compute());
        w.set_mode(Mode::Cut);
        assert_eq!(w.current_name().as_deref(), Some("part.svg"));
        // the extension is read in any case
        let upper = s.write("PART2.SVG", DRAWING);
        assert!(w.open_dropped(&upper));
    }

    #[test]
    fn a_drawing_that_cannot_be_read_is_refused_and_the_one_that_was_open_stays() {
        let (s, mut w, _p) = drawn("vec-refuse");
        let bad = s.write("bad.svg", "<svg");
        assert!(!w.open_vector(&bad));
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("bad.svg")));
        assert_eq!(w.rows.len(), 2);
        assert_eq!(w.current_name().as_deref(), Some("part.svg"));
        let entity = s.write("entity.svg", r#"<!DOCTYPE svg [<!ENTITY a "b">]><svg/>"#);
        assert!(!w.open_vector(&entity));
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("entities")));
        // larger than the limit of the settings
        w.settings.read.limits.max_file_bytes = 10;
        let again = s.write("again.svg", DRAWING);
        assert!(!w.open_vector(&again));
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("larger")));
        assert!(!w.open_vector(&s.0.join("missing.svg")));
    }

    #[test]
    fn cutting_needs_a_drawing() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Cut);
        assert!(!w.can_compute());
        assert!(!w.compute());
        assert_eq!(w.status, Status::NeedVector);
        assert!(w.status.is_problem());
        assert_eq!(
            w.suggested_output_for(Job::ExportGcode),
            Some(PathBuf::from("calibration.nc"))
        );
    }

    #[test]
    fn a_dxf_drawing_is_cut_by_layer() {
        let s = Scratch::new("vec-dxf");
        let dxf = "0\nSECTION\n2\nENTITIES\n0\nCIRCLE\n8\nHoles\n10\n10\n20\n10\n40\n2\n0\nLINE\n8\nScore\n10\n0\n20\n0\n11\n20\n21\n0\n0\nENDSEC\n0\nEOF\n";
        let p = s.write("plate.dxf", dxf);
        let mut w = Window::new(Lang::En);
        assert!(w.open_vector(&p));
        let keys: Vec<&str> = w.rows.iter().map(|r| r.key.as_str()).collect();
        assert_eq!(keys, vec!["holes", "score"]);
        w.set_layer_mode(1, LayerMode::Engrave);
        assert!(w.compute());
        let (layers, paths, cut_mm, engrave_mm) = cut_summary(&w);
        assert_eq!((layers, paths), (2, 2));
        // the line is engraved at its length, the hole is a circle of radius 2
        assert_eq!(engrave_mm, 20.0);
        assert!(cut_mm > 12.4 && cut_mm < 12.57, "{cut_mm}");
        assert_eq!(
            w.suggested_output_for(Job::ExportGcode),
            Some(s.0.join("plate.nc"))
        );
    }

    #[test]
    fn the_notes_of_the_reading_are_kept_for_the_window() {
        let s = Scratch::new("vec-notes");
        let p = s.write(
            "n.svg",
            r##"<svg width="20mm" height="20mm" viewBox="0 0 20 20"><text x="0" y="0">hello</text><path d="M0 0 L10 0" stroke="#f00"/></svg>"##,
        );
        let mut w = Window::new(Lang::En);
        assert!(w.open_vector(&p));
        assert_eq!(w.warnings.len(), 1);
        assert!(w.compute());
        assert_eq!(
            w.warnings.len(),
            1,
            "the note of the reading is still there after the plan"
        );
        assert!(w.warnings[0].contains("text"));
    }

    #[test]
    fn the_status_of_the_vector_work_speaks_every_language() {
        let opened = Status::VectorOpened {
            name: "a.svg".into(),
            shapes: 3,
            layers: 2,
        };
        assert_eq!(opened.text(Lang::En), "a.svg: 3 shapes in 2 layers");
        assert_eq!(opened.text(Lang::Es), "a.svg: 3 formas en 2 capas");
        assert_eq!(opened.text(Lang::Pt), "a.svg: 3 formas em 2 camadas");
        let done = Status::Done(Summary::Cut {
            layers: 2,
            paths: 3,
            cut_mm: 98.8,
            engrave_mm: 0.0,
            travel_mm: 12.4,
            seconds: 9.6,
        });
        assert_eq!(
            done.text(Lang::En),
            "2 layers, 3 paths, 99 mm cut, 0 mm engraved, 12 mm of travel, about 10 s"
        );
        assert_eq!(
            Status::ConfigLoaded("x.cfg".into()).text(Lang::En),
            "Settings read from x.cfg"
        );
        assert!(Status::NeedVector.text(Lang::De).contains("SVG"));
        for l in Lang::ALL {
            assert!(!done.text(l).contains('{'), "{}", l.code());
            assert!(!opened.text(l).contains('{'), "{}", l.code());
        }
    }

    #[test]
    fn the_travel_between_contours_is_drawn_only_when_it_is_asked_for() {
        let g = "G21\nM4 S0\nG0 X10 Y0 S0\nG1 X10 Y5 S500\nS0\nG0 X0 Y0\n";
        let (plain, _) = passes(g, 1000);
        assert_eq!(plain.len(), 1, "only the G1 move is a pass");
        let (all, _) = passes_of(g, 1000, true);
        assert_eq!(all.len(), 3);
        assert!(!all[0].burn && all[1].burn && !all[2].burn);
        assert_eq!(
            (all[0].x0, all[0].y0, all[0].x1, all[0].y1),
            (0.0, 0.0, 10.0, 0.0)
        );
        assert_eq!(
            (all[2].x0, all[2].y0, all[2].x1, all[2].y1),
            (10.0, 5.0, 0.0, 0.0)
        );
        assert!((all[1].level - 0.5).abs() < 1e-12);
    }

    #[test]
    fn each_job_lists_the_files_it_can_open() {
        assert!(Job::OpenImage.extensions().contains(&"png"));
        assert!(Job::OpenImage.extensions().contains(&"pgm"));
        assert!(Job::OpenImage.extensions().contains(&"svg"));
        assert!(Job::OpenImage.extensions().contains(&"dxf"));
        assert_eq!(Job::OpenConfig.extensions(), &["cfg"]);
        assert!(
            Job::ExportGcode.is_export()
                && !Job::OpenImage.is_export()
                && !Job::OpenConfig.is_export()
        );
        assert_eq!(Kind::ALL.len(), 10);
    }

    fn text_of(w: &Window, key: Key) -> String {
        w.fields.iter().find(|f| f.key == key).unwrap().text.clone()
    }

    /// A library with a way of working for a picture and one for cutting.
    const LIBRARY: &str = "[material photo]\npower = 30\nspeed = 2500\ndot = 0.2\noverscan = 1\ndither = bayer\ngamma = 1.4\ncontrast = 5\nbrightness = -3\ninvert = on\nauto_level = on\nthreshold = 90\n\n[material Cut 3 mm]\npower = 90\nspeed = 300\npasses = 2\nkerf = 0.15\n";

    fn engraved_gcode(w: &Window) -> String {
        w.done.as_ref().unwrap().gcode.clone()
    }

    #[test]
    fn the_tone_curve_of_the_boxes_is_applied_like_the_command_line_applies_it() {
        let (_s, mut w) = ready("tone");
        assert!(w.tone().unwrap().is_identity());
        assert!(w.compute());
        let plain = engraved_gcode(&w);
        // inverted: the right half burns and the left half does not
        w.set_tone_invert(true);
        assert!(w.stale);
        assert!(w.compute());
        let img = from_bytes(PICTURE.as_bytes()).unwrap();
        let tone = Tone {
            invert: true,
            ..Tone::default()
        };
        let dots = dither(
            &tone.apply(&img.resize(8, 4).unwrap()).unwrap(),
            Method::Threshold(128),
        );
        let expected = engrave(&dots, &Params::default()).unwrap();
        assert_eq!(engraved_gcode(&w), expected.gcode);
        assert_ne!(engraved_gcode(&w), plain);
        // the other switch and the three boxes
        w.set_tone_invert(false);
        w.set_tone_auto_level(true);
        set(&mut w, Key::Gamma, "1.5");
        set(&mut w, Key::Contrast, "20");
        set(&mut w, Key::Brightness, "-10");
        let t = w.tone().unwrap();
        assert_eq!(
            (t.gamma, t.contrast, t.brightness, t.invert, t.auto_level),
            (1.5, 20.0, -10.0, false, true)
        );
        // a brightness of 100 leaves nothing to burn
        set(&mut w, Key::Brightness, "100");
        w.set_tone_auto_level(false);
        assert!(w.compute());
        assert!(matches!(
            w.done.as_ref().unwrap().summary,
            Summary::Engraved { runs: 0, .. }
        ));
    }

    #[test]
    fn a_tone_box_that_is_not_valid_says_which() {
        let (_s, mut w) = ready("tone-bad");
        set(&mut w, Key::Gamma, "fast");
        assert!(!w.compute());
        assert_eq!(w.status, Status::BadValue(Msg::Gamma));
        set(&mut w, Key::Gamma, "0");
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("gamma")),
            "{:?}",
            w.status
        );
        set(&mut w, Key::Gamma, "1");
        set(&mut w, Key::Contrast, "101");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("contrast")));
        set(&mut w, Key::Contrast, "0");
        set(&mut w, Key::Brightness, "");
        assert!(!w.compute());
        assert_eq!(w.status, Status::BadValue(Msg::Brightness));
    }

    #[test]
    fn a_power_or_a_speed_over_the_limit_is_refused_and_never_lowered() {
        let (_s, mut w) = ready("limits");
        assert_eq!(w.limits().unwrap(), (100.0, 30_000.0));
        set(&mut w, Key::MaxPower, "40");
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("max_power_percent")),
            "{:?}",
            w.status
        );
        // the box of the power is left as it was typed
        assert_eq!(text_of(&w, Key::Power), "50");
        set(&mut w, Key::Power, "40");
        assert!(w.compute());
        set(&mut w, Key::MaxSpeed, "2000");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("max_speed_mm_min")));
        set(&mut w, Key::Feed, "2000");
        assert!(w.compute());
        // a limit that is not a limit is a bad box
        for (key, bad, label) in [
            (Key::MaxPower, "0", Msg::MaxPower),
            (Key::MaxPower, "100.5", Msg::MaxPower),
            (Key::MaxPower, "x", Msg::MaxPower),
            (Key::MaxSpeed, "0", Msg::MaxSpeed),
            (Key::MaxSpeed, "30001", Msg::MaxSpeed),
        ] {
            let (_s2, mut v) = ready("limits-bad");
            set(&mut v, key, bad);
            assert!(!v.compute(), "{bad}");
            assert_eq!(v.status, Status::BadValue(label), "{bad}");
        }
    }

    #[test]
    fn the_limits_hold_over_the_layers_of_a_drawing_and_over_the_grid() {
        let (_s, mut w, _p) = drawn("limits-cut");
        set(&mut w, Key::MaxPower, "30");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("max_power_percent")));
        set(&mut w, Key::MaxPower, "100");
        set(&mut w, Key::MaxSpeed, "500");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("max_speed_mm_min")));
        set(&mut w, Key::MaxSpeed, "600");
        assert!(w.compute());
        // the grid: 20, 40, 60 and 80 % at 1000, 2000 and 3000 mm/min
        w.set_mode(Mode::Calibrate);
        set(&mut w, Key::MaxPower, "50");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("a power of the grid")));
        set(&mut w, Key::MaxPower, "100");
        set(&mut w, Key::MaxSpeed, "2500");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("a speed of the grid")));
        set(&mut w, Key::MaxSpeed, "3000");
        assert!(w.compute());
    }

    #[test]
    fn a_file_of_settings_puts_its_tone_and_its_limits_in_the_boxes() {
        let (s, mut w) = ready("tone-config");
        let cfg = s.write(
            "t.cfg",
            "[tone]\ngamma = 1.4\ncontrast = 10\nbrightness = -5\ninvert = on\nauto_level = on\n[machine]\nmax_power_percent = 70\nmax_speed_mm_min = 5000\n",
        );
        assert!(w.load_config(&cfg));
        assert_eq!(text_of(&w, Key::Gamma), "1.4");
        assert_eq!(text_of(&w, Key::Contrast), "10");
        assert_eq!(text_of(&w, Key::Brightness), "-5");
        assert!(w.tone_invert && w.tone_auto_level);
        assert_eq!(w.limits().unwrap(), (70.0, 5000.0));
        // a file with a mistake in the tone changes nothing
        let bad = s.write("b.cfg", "[tone]\ngamma = 0\n");
        assert!(!w.load_config(&bad));
        assert_eq!(text_of(&w, Key::Gamma), "1.4");
        // a file without the section brings the boxes back to the default curve
        let plain = s.write("p.cfg", "[machine]\ns_max = 1000\n");
        assert!(w.load_config(&plain));
        assert!(w.tone().unwrap().is_identity());
        assert_eq!(w.limits().unwrap(), (100.0, 30_000.0));
    }

    #[test]
    fn a_material_fills_the_boxes_and_the_limits_still_hold_over_it() {
        let (s, mut w) = ready("material");
        let lib = s.write("lib.cfg", LIBRARY);
        assert!(w.load_materials(&lib));
        assert_eq!(w.status, Status::MaterialsLoaded("lib.cfg".into(), 2));
        assert_eq!(w.material_names(), vec!["photo", "Cut 3 mm"]);
        assert!(w.apply_material(" PHOTO "));
        assert_eq!(w.status, Status::MaterialApplied("photo".into()));
        assert_eq!(w.material.as_deref(), Some("photo"));
        for (key, text) in [
            (Key::Power, "30"),
            (Key::Feed, "2500"),
            (Key::DotMm, "0.2"),
            (Key::Overscan, "1"),
            (Key::Gamma, "1.4"),
            (Key::Contrast, "5"),
            (Key::Brightness, "-3"),
            (Key::Threshold, "90"),
            // what the material does not say stays as it was
            (Key::SMax, "1000"),
            (Key::WidthMm, "0.8"),
        ] {
            assert_eq!(text_of(&w, key), text, "{key:?}");
        }
        assert_eq!(w.kind, Kind::Bayer);
        assert!(w.tone_invert && w.tone_auto_level && !w.overscan_auto);
        assert!(w.stale || w.done.is_none());
        // the power of the material is over the limit of the machine: refused, and the box keeps what the material said
        set(&mut w, Key::MaxPower, "20");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("max_power_percent")));
        assert_eq!(text_of(&w, Key::Power), "30");
        set(&mut w, Key::MaxPower, "100");
        assert!(w.compute());
        // a material that is not in the library, and a library that cannot be read, change nothing
        assert!(!w.apply_material("plasma"));
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("plasma")));
        assert_eq!(w.material.as_deref(), Some("photo"));
        let bad = s.write("bad.cfg", "[material x]\npower = 500\n");
        assert!(!w.load_materials(&bad));
        assert!(matches!(&w.status, Status::Failed(_)));
        assert_eq!(w.material_names().len(), 2);
        assert!(!w.load_materials(Path::new("/no/such/folder/lib.cfg")));
    }

    #[test]
    fn a_material_fills_the_table_of_layers_of_a_drawing() {
        let (s, mut w, _p) = drawn("material-rows");
        let lib = s.write("lib.cfg", LIBRARY);
        assert!(w.load_materials(&lib));
        w.set_layer_mode(0, LayerMode::Engrave);
        assert!(w.apply_material("cut 3 mm"));
        for r in &w.rows {
            assert_eq!(r.fields[LayerField::Power as usize], "90");
            assert_eq!(r.fields[LayerField::Speed as usize], "300");
            assert_eq!(r.fields[LayerField::Passes as usize], "2");
            assert_eq!(r.fields[LayerField::Kerf as usize], "0.15");
        }
        // the mode of a layer is the person's, not the material's
        assert_eq!(w.rows[0].mode, LayerMode::Engrave);
        assert_eq!(w.rows[1].mode, LayerMode::Cut);
        assert!(w.compute());
        // 90 % of 1000 is S900
        assert!(engraved_gcode(&w).contains(" S900\n"));
        // the limit of power holds over it
        set(&mut w, Key::MaxPower, "80");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("max_power_percent")));
    }

    #[test]
    fn the_cross_hatch_is_a_box_of_the_table_that_a_file_and_a_material_can_fill() {
        let (s, mut w, _p) = drawn("cross");
        assert!(w.rows.iter().all(|r| !r.hatch_cross));
        w.set_layer_mode(0, LayerMode::Engrave);
        assert!(w.compute());
        let once = cut_summary(&w).3;
        // the box makes the work stale and doubles the length that is engraved
        w.set_layer_cross(0, true);
        assert!(w.stale);
        assert!(w.compute());
        let twice = cut_summary(&w).3;
        assert!((twice - 2.0 * once).abs() < 1e-6, "{once} {twice}");
        assert!(w.vector_settings().unwrap().layers[0].1.hatch_cross);
        w.set_layer_cross(0, false);
        assert!(w.compute());
        assert!((cut_summary(&w).3 - once).abs() < 1e-6);
        // a material turns it on or off for every layer, and one that says nothing leaves it
        let lib = s.write(
            "cross.cfg",
            "[material on]
hatch_cross = on
[material off]
hatch_cross = off
[material none]
power = 10
",
        );
        assert!(w.load_materials(&lib));
        assert!(w.apply_material("on"));
        assert!(w.rows.iter().all(|r| r.hatch_cross));
        assert!(w.apply_material("none"));
        assert!(w.rows.iter().all(|r| r.hatch_cross));
        assert!(w.apply_material("off"));
        assert!(w.rows.iter().all(|r| !r.hatch_cross));
        // a file of settings fills it for the layer it names
        let cfg = s.write(
            "c.cfg",
            "[layer #ff0000]
mode = engrave
hatch_cross = on
",
        );
        assert!(w.load_config(&cfg));
        assert!(w.rows[0].hatch_cross && !w.rows[1].hatch_cross);
        assert!(Msg::HatchCross.tr(Lang::Pt).contains("cruzada"));
    }

    #[test]
    fn the_air_box_is_off_until_ticked_and_writes_the_word_of_the_machine() {
        let (s, mut w, _p) = drawn("air");
        assert!(w.rows.iter().all(|r| !r.air && !r.air_chosen));
        assert!(w.air_choices().is_empty());
        // ticked without a word in [machine]: nothing is written and the window says so
        assert!(w.compute());
        w.set_layer_air(0, true);
        assert!(w.stale);
        assert!(w.air_has_no_word());
        assert!(w.compute());
        let code = engraved_gcode(&w);
        assert!(
            !code.contains("\nM7\n") && !code.contains("\nM8\n"),
            "{code}"
        );
        // with M7 in the settings the box writes it and M9 puts it off
        let cfg = s.write("air.cfg", "[machine]\nair_command = m7\n");
        assert!(w.load_config(&cfg));
        w.set_layer_air(0, true);
        assert!(!w.air_has_no_word());
        assert!(w.compute());
        let code = engraved_gcode(&w);
        assert!(code.contains("\nM7\n") && code.contains("\nM9\n"), "{code}");
        assert!(!code.contains("\nM8\n"), "{code}");
        assert_eq!(w.air_choices().get(&w.rows[0].key), Some(&true));
        assert_eq!(w.air_choices().len(), 1);
        // a settings file that asks for air ticks the box without it being a choice of the person
        let cfg = s.write(
            "all.cfg",
            "[machine]\nair_command = m8\n[layer #ff0000]\nair = on\n",
        );
        assert!(w.load_config(&cfg));
        assert!(w.rows[0].air && !w.rows[1].air);
        assert!(w.air_choices().is_empty());
    }

    #[test]
    fn the_text_mode_burns_the_words_like_the_command_and_says_what_it_made() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Text);
        assert!(w.can_compute());
        // the boxes start from the settings of [text]
        let d = TextSettings::default();
        assert_eq!(text_of(&w, Key::TextHeight), d.height_mm.to_string());
        assert_eq!(text_of(&w, Key::TextPower), d.power_percent.to_string());
        assert_eq!(text_of(&w, Key::TextPasses), d.passes.to_string());
        assert_eq!(text_of(&w, Key::TextMaxChars), d.max_chars.to_string());
        // no words: nothing to burn
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("nothing to burn")),
            "{:?}",
            w.status
        );
        w.set_words("Phoenix 2".to_string());
        assert!(w.compute());
        let m = text::Machine {
            s_max: 1000,
            max_power_percent: 100.0,
            max_speed_mm_min: 30_000.0,
            bed_mm: None,
        };
        let (g, l) = text::program("Phoenix 2", (0.0, 0.0), &d, &m).unwrap();
        let done = w.done.as_ref().unwrap();
        assert_eq!(done.gcode, g);
        assert_eq!(
            done.summary,
            Summary::Texted {
                chars: 9,
                width_mm: l.width_mm,
                height_mm: l.height_mm,
                strokes: l.strokes.len()
            }
        );
        assert!(w.status.text(Lang::En).starts_with("Text: 9 characters, "));
        assert!(w.status.text(Lang::Pt).starts_with("Texto: 9 caracteres, "));
        // the strokes are drawn and the text is written with the header of the command line
        assert!(w.segs.iter().any(|s| s.burn));
        assert!(w.bounds().is_some());
        assert_eq!(
            w.suggested_output_for(Job::ExportGcode),
            Some(PathBuf::from("text.nc"))
        );
        let s = Scratch::new("text-export");
        let out = s.0.join("text.nc");
        assert!(w.export(&out));
        let text = fs::read_to_string(&out).unwrap();
        assert!(text.contains("; tools: laser, S 0-1000, text with a font of strokes"));
        assert!(text.ends_with("M2\n"));
        // the words changing makes the work stale, the same words do not
        w.set_words("Phoenix 2".to_string());
        assert!(!w.stale);
        w.set_words("Phoenix 3".to_string());
        assert!(w.stale);
    }

    #[test]
    fn the_text_mode_refuses_what_the_font_or_the_limits_do_not_allow_and_names_the_box() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Text);
        w.set_words("AB".to_string());
        assert!(w.compute());
        // a letter that the font has not is refused, never skipped
        w.set_words("caf\u{4e2d}".to_string());
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("not in the font")));
        w.set_words("AB".to_string());
        // a number of characters over the limit of the box
        set(&mut w, Key::TextMaxChars, "1");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("max_chars")));
        set(&mut w, Key::TextMaxChars, "200");
        // the power and the speed obey the limits of the machine
        set(&mut w, Key::MaxPower, "10");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("the power of the text")));
        set(&mut w, Key::MaxPower, "100");
        set(&mut w, Key::MaxSpeed, "500");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("the speed of the text")));
        set(&mut w, Key::MaxSpeed, "30000");
        // work outside of the bed is refused, not cut down
        w.settings.machine.bed_mm = Some((10.0, 10.0));
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("outside of the bed")));
        w.settings.machine.bed_mm = None;
        assert!(w.compute());
        // a box that is not a number, or not a whole number, says which one
        for (key, text, label) in [
            (Key::TextHeight, "", Msg::TextHeight),
            (Key::TextSpacing, "x", Msg::TextSpacing),
            (Key::TextPasses, "2.5", Msg::Passes),
            (Key::TextPasses, "0", Msg::Passes),
            (Key::TextPasses, "21", Msg::Passes),
            (Key::TextMaxChars, "0", Msg::TextMaxChars),
            (Key::TextMaxMinutes, "x", Msg::MaxMinutes),
        ] {
            let before = text_of(&w, key);
            set(&mut w, key, text);
            assert!(!w.compute(), "{key:?} {text}");
            assert_eq!(w.status, Status::BadValue(label), "{key:?} {text}");
            set(&mut w, key, &before);
        }
        // the words that are not in the text are the person's: a parenthesis never reaches a comment of the program
        w.set_words("A) (B".to_string());
        assert!(w.compute());
        for line in w.done.as_ref().unwrap().gcode.lines() {
            if line.starts_with('(') {
                assert!(line.starts_with("(text of ") && line.matches(')').count() == 1);
            }
        }
    }

    #[test]
    fn a_file_of_settings_fills_the_boxes_of_the_text_and_the_words_speak_every_language() {
        let s = Scratch::new("text-config");
        let cfg = s.write(
            "t.cfg",
            "[text]\nheight_mm = 5\nmax_height_mm = 50\nspacing_percent = 10\nline_spacing_percent = 20\npower_percent = 12\nspeed_mm_min = 800\npasses = 2\nmax_chars = 40\n",
        );
        let mut w = Window::new(Lang::En);
        assert!(w.load_config(&cfg));
        for (key, text) in [
            (Key::TextHeight, "5"),
            (Key::TextMaxHeight, "50"),
            (Key::TextSpacing, "10"),
            (Key::TextLineSpacing, "20"),
            (Key::TextPower, "12"),
            (Key::TextSpeed, "800"),
            (Key::TextPasses, "2"),
            (Key::TextMaxChars, "40"),
        ] {
            assert_eq!(text_of(&w, key), text, "{key:?}");
        }
        w.set_mode(Mode::Text);
        w.set_words("OK".to_string());
        assert!(w.compute());
        // two passes at 12 % of 1000
        let g = &w.done.as_ref().unwrap().gcode;
        assert!(g.contains("S120 F800"), "{g}");
        for l in Lang::ALL {
            for m in [
                Msg::ModeText,
                Msg::TextWords,
                Msg::TextHeight,
                Msg::TextMaxHeight,
                Msg::TextSpacing,
                Msg::TextLineSpacing,
                Msg::TextMaxChars,
            ] {
                assert!(!m.tr(l).is_empty());
            }
            let said = w.status.text(l);
            assert!(said.contains("2"), "{said}");
        }
    }

    #[test]
    fn the_qr_mode_burns_the_data_like_the_command_and_says_what_it_made() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Qr);
        assert!(w.can_compute());
        // the boxes start from the settings of [qr]
        let d = QrSettings::default();
        assert_eq!(text_of(&w, Key::QrModule), d.module_mm.to_string());
        assert_eq!(text_of(&w, Key::QrMaxBytes), d.max_bytes.to_string());
        assert_eq!(text_of(&w, Key::QrMaxVersion), d.max_version.to_string());
        assert_eq!(w.qr_ecc, d.ecc);
        // no data: nothing to encode
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("nothing to encode")),
            "{:?}",
            w.status
        );
        w.set_qr_data("EH3D 42".to_string());
        assert!(w.compute());
        let m = qr::Machine {
            s_max: 1000,
            max_power_percent: 100.0,
            max_speed_mm_min: 30_000.0,
            bed_mm: None,
        };
        let (g, sym) = qr::program("EH3D 42", (0.0, 0.0), &d, &m).unwrap();
        let done = w.done.as_ref().unwrap();
        assert_eq!(done.gcode, g);
        assert_eq!(
            done.summary,
            Summary::QrMade {
                bytes: 7,
                version: 1,
                modules: sym.size,
                side_mm: 21.0
            }
        );
        assert_eq!(
            w.status.text(Lang::En),
            "QR code: 7 bytes, version 1, 21 modules a side, 21.0 mm a side"
        );
        assert!(w
            .status
            .text(Lang::Pt)
            .starts_with("Código QR: 7 bytes, versão 1"));
        // the level of the box is the one that is burnt, and changing it makes the work stale
        w.set_qr_ecc(QrEcc::H);
        assert!(w.stale);
        assert!(w.compute());
        let h = QrSettings { ecc: QrEcc::H, ..d };
        assert_eq!(
            w.done.as_ref().unwrap().gcode,
            qr::program("EH3D 42", (0.0, 0.0), &h, &m).unwrap().0
        );
        // the strokes are drawn and the program is written with the header of the command line
        assert!(w.segs.iter().any(|s| s.burn));
        assert!(w.bounds().is_some());
        assert_eq!(
            w.suggested_output_for(Job::ExportGcode),
            Some(PathBuf::from("qr.nc"))
        );
        let s = Scratch::new("qr-export");
        let out = s.0.join("qr.nc");
        assert!(w.export(&out));
        let text = fs::read_to_string(&out).unwrap();
        assert!(text.contains("; tools: laser, S 0-1000, QR code filled with lines"));
        assert!(text.ends_with("M2\n"));
        w.set_qr_data("EH3D 42".to_string());
        assert!(!w.stale);
        w.set_qr_data("EH3D 43".to_string());
        assert!(w.stale);
    }

    #[test]
    fn the_qr_mode_can_burn_the_light_modules_and_a_file_of_settings_turns_it_on() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Qr);
        w.set_qr_data("EH3D 42".to_string());
        assert!(!w.qr_invert);
        assert!(w.compute());
        let plain = w.done.as_ref().unwrap().gcode.clone();
        w.set_qr_invert(true);
        assert!(w.stale);
        assert!(w.compute());
        let m = qr::Machine {
            s_max: 1000,
            max_power_percent: 100.0,
            max_speed_mm_min: 30_000.0,
            bed_mm: None,
        };
        let d = QrSettings {
            invert: true,
            ..QrSettings::default()
        };
        let flipped = w.done.as_ref().unwrap().gcode.clone();
        assert_eq!(
            flipped,
            qr::program("EH3D 42", (0.0, 0.0), &d, &m).unwrap().0
        );
        assert_ne!(flipped, plain);
        // setting the same value again changes nothing
        w.set_qr_invert(true);
        assert!(!w.stale);
        let s = Scratch::new("qr-invert");
        let cfg = s.write("i.cfg", "[qr]\ninvert = on\n");
        let mut v = Window::new(Lang::En);
        assert!(v.load_config(&cfg));
        assert!(v.qr_invert);
        let off = s.write("o.cfg", "[qr]\ninvert = off\n");
        assert!(v.load_config(&off));
        assert!(!v.qr_invert);
        for l in Lang::ALL {
            assert!(!Msg::QrInvert.tr(l).is_empty());
        }
    }

    #[test]
    fn the_text_and_the_qr_code_can_be_burnt_as_mirror_images_and_a_file_turns_it_on() {
        let m = text::Machine {
            s_max: 1000,
            max_power_percent: 100.0,
            max_speed_mm_min: 30_000.0,
            bed_mm: None,
        };
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Text);
        w.set_words("EH3D".to_string());
        assert!(w.compute());
        let plain = w.done.as_ref().unwrap().gcode.clone();
        w.set_text_mirror(true);
        assert!(w.stale);
        assert!(w.compute());
        let t = TextSettings {
            mirror: true,
            ..TextSettings::default()
        };
        let flipped = w.done.as_ref().unwrap().gcode.clone();
        assert_eq!(
            flipped,
            text::program("EH3D", (0.0, 0.0), &t, &m).unwrap().0
        );
        assert_ne!(flipped, plain);
        w.set_text_mirror(true);
        assert!(!w.stale);
        // the QR code has its own switch
        w.set_mode(Mode::Qr);
        w.set_qr_data("EH3D 42".to_string());
        assert!(w.compute());
        let plain = w.done.as_ref().unwrap().gcode.clone();
        w.set_qr_mirror(true);
        assert!(w.stale);
        assert!(w.compute());
        assert_ne!(w.done.as_ref().unwrap().gcode, plain);
        assert!(w.done.as_ref().unwrap().gcode.contains(", mirrored)"));
        // a file of settings turns both on, and another turns them off
        let s = Scratch::new("mirror-config");
        let on = s.write("m.cfg", "[text]\nmirror = on\n[qr]\nmirror = on\n");
        let mut v = Window::new(Lang::En);
        assert!(v.load_config(&on));
        assert!(v.text_mirror && v.qr_mirror);
        let off = s.write("n.cfg", "[text]\nmirror = off\n");
        assert!(v.load_config(&off));
        assert!(!v.text_mirror && !v.qr_mirror);
        for l in Lang::ALL {
            assert!(!Msg::Mirror.tr(l).is_empty());
        }
    }

    #[test]
    fn the_rows_of_the_text_can_be_aligned_in_the_window_and_a_file_of_settings_sets_it() {
        let m = text::Machine {
            s_max: 1000,
            max_power_percent: 100.0,
            max_speed_mm_min: 30_000.0,
            bed_mm: None,
        };
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Text);
        w.set_words("EH3D 42\nLA".to_string());
        assert_eq!(w.text_align, TextAlign::Left);
        assert!(w.compute());
        let left = w.done.as_ref().unwrap().gcode.clone();
        w.set_text_align(TextAlign::Right);
        assert!(w.stale);
        assert!(w.compute());
        let t = TextSettings {
            align: TextAlign::Right,
            ..TextSettings::default()
        };
        let right = w.done.as_ref().unwrap().gcode.clone();
        assert_eq!(
            right,
            text::program("EH3D 42\nLA", (0.0, 0.0), &t, &m).unwrap().0
        );
        assert_ne!(left, right);
        w.set_text_align(TextAlign::Right);
        assert!(!w.stale);
        let s = Scratch::new("align-config");
        let cfg = s.write("a.cfg", "[text]\nalign = centre\n");
        let mut v = Window::new(Lang::En);
        assert!(v.load_config(&cfg));
        assert_eq!(v.text_align, TextAlign::Centre);
        for l in Lang::ALL {
            for msg in [
                Msg::TextAlign,
                Msg::AlignLeft,
                Msg::AlignCentre,
                Msg::AlignRight,
            ] {
                assert!(!msg.tr(l).is_empty());
            }
        }
    }

    #[test]
    fn a_burning_that_would_take_too_long_is_refused_and_the_time_is_a_box_a_file_fills() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Text);
        w.set_words("EH3D 42".to_string());
        assert_eq!(text_of(&w, Key::TextMaxMinutes), "240");
        assert!(w.compute());
        set(&mut w, Key::TextSpeed, "1");
        set(&mut w, Key::TextPasses, "20");
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("max_minutes")),
            "{:?}",
            w.status
        );
        set(&mut w, Key::TextSpeed, "1000");
        set(&mut w, Key::TextPasses, "1");
        assert!(w.compute());
        w.set_mode(Mode::Qr);
        w.set_qr_data("EH3D 42".to_string());
        assert_eq!(text_of(&w, Key::QrMaxMinutes), "240");
        assert!(w.compute());
        set(&mut w, Key::QrSpeed, "1");
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("max_minutes")),
            "{:?}",
            w.status
        );
        set(&mut w, Key::QrMaxMinutes, "1440");
        set(&mut w, Key::QrSpeed, "1");
        let longest = w.compute();
        // at 1 mm/min a symbol takes days: even the highest limit refuses it
        assert!(!longest);
        set(&mut w, Key::QrSpeed, "1000");
        set(&mut w, Key::QrMaxMinutes, "0");
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("max_minutes")),
            "{:?}",
            w.status
        );
        // a file of settings fills both boxes
        let s = Scratch::new("minutes-config");
        let cfg = s.write(
            "m.cfg",
            "[text]\nmax_minutes = 12\n[qr]\nmax_minutes = 34\n",
        );
        assert!(w.load_config(&cfg));
        assert_eq!(text_of(&w, Key::TextMaxMinutes), "12");
        assert_eq!(text_of(&w, Key::QrMaxMinutes), "34");
        for l in Lang::ALL {
            assert!(!Msg::MaxMinutes.tr(l).is_empty());
        }
    }

    #[test]
    fn the_border_around_an_inverted_qr_code_is_a_box_that_the_size_the_bed_and_the_switch_hold() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Qr);
        w.set_qr_data("EH3D 42".to_string());
        assert_eq!(text_of(&w, Key::QrBorder), "0");
        // a border needs the symbol to be inverted
        set(&mut w, Key::QrBorder, "2");
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("border_modules")),
            "{:?}",
            w.status
        );
        w.set_qr_invert(true);
        assert!(w.compute());
        // the status line gives the side of the burnt square, border included (21 + 4 modules of 1 mm)
        assert_eq!(
            w.status.text(Lang::En),
            "QR code: 7 bytes, version 1, 21 modules a side, 25.0 mm a side"
        );
        let m = qr::Machine {
            s_max: 1000,
            max_power_percent: 100.0,
            max_speed_mm_min: 30_000.0,
            bed_mm: None,
        };
        let q = QrSettings {
            invert: true,
            border_modules: 2,
            ..QrSettings::default()
        };
        assert_eq!(
            w.done.as_ref().unwrap().gcode,
            qr::program("EH3D 42", (0.0, 0.0), &q, &m).unwrap().0
        );
        // the bed holds the square with its border
        w.settings.machine.bed_mm = Some((24.0, 50.0));
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("outside of the bed")));
        w.settings.machine.bed_mm = None;
        // a file of settings fills the box
        let s = Scratch::new("border-config");
        let cfg = s.write("b.cfg", "[qr]\ninvert = on\nborder_modules = 3\n");
        assert!(w.load_config(&cfg));
        assert_eq!(text_of(&w, Key::QrBorder), "3");
        assert!(w.qr_invert);
        assert!(w.compute());
        for l in Lang::ALL {
            assert!(!Msg::QrBorder.tr(l).is_empty());
        }
    }

    #[test]
    fn the_qr_mode_refuses_what_does_not_fit_or_is_over_a_limit_and_names_the_box() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Qr);
        w.set_qr_data("A".to_string());
        assert!(w.compute());
        // more bytes than the box allows, and more than the version allows
        set(&mut w, Key::QrMaxBytes, "3");
        w.set_qr_data("ABCD".to_string());
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("max_bytes")));
        set(&mut w, Key::QrMaxBytes, "40");
        set(&mut w, Key::QrMaxVersion, "1");
        w.set_qr_data("a".repeat(15));
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("max_version") && e.contains("version 2"))
        );
        set(&mut w, Key::QrMaxVersion, "4");
        assert!(w.compute());
        // a symbol larger than the size that is allowed
        set(&mut w, Key::QrMaxSize, "20");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("max_size_mm")));
        set(&mut w, Key::QrMaxSize, "100");
        // the limits of the machine hold over the power and the speed
        set(&mut w, Key::MaxPower, "10");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("the power of the QR code")));
        set(&mut w, Key::MaxPower, "100");
        set(&mut w, Key::MaxSpeed, "500");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("the speed of the QR code")));
        set(&mut w, Key::MaxSpeed, "30000");
        // work outside of the bed
        w.settings.machine.bed_mm = Some((10.0, 10.0));
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("outside of the bed")));
        w.settings.machine.bed_mm = None;
        assert!(w.compute());
        // the run-up of the overscan goes out of the bed before the symbol does, and a value out of range names its box
        set(&mut w, Key::QrOverscan, "2");
        w.settings.machine.bed_mm = Some((26.0, 50.0));
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("overscan_mm")),
            "{:?}",
            w.status
        );
        w.settings.machine.bed_mm = None;
        assert!(w.compute());
        set(&mut w, Key::QrOverscan, "21");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("overscan_mm")));
        set(&mut w, Key::QrOverscan, "0");
        // a box that is not a number or not a whole number says which one
        for (key, text, label) in [
            (Key::QrModule, "", Msg::QrModuleMm),
            (Key::QrLine, "x", Msg::QrLineMm),
            (Key::QrPasses, "2.5", Msg::Passes),
            (Key::QrPasses, "21", Msg::Passes),
            (Key::QrMaxBytes, "79", Msg::QrMaxBytes),
            (Key::QrMaxVersion, "5", Msg::QrMaxVersion),
            (Key::QrMaxLines, "0", Msg::QrMaxLines),
            (Key::QrOverscan, "x", Msg::Overscan),
            (Key::QrMaxMinutes, "x", Msg::MaxMinutes),
            (Key::QrBorder, "9", Msg::QrBorder),
            (Key::QrBorder, "1.5", Msg::QrBorder),
        ] {
            let before = text_of(&w, key);
            set(&mut w, key, text);
            assert!(!w.compute(), "{key:?} {text}");
            assert_eq!(w.status, Status::BadValue(label), "{key:?} {text}");
            set(&mut w, key, &before);
        }
        // the data is never in a comment of the program
        w.set_qr_data("A) (B".to_string());
        assert!(w.compute());
        for line in w.done.as_ref().unwrap().gcode.lines() {
            if line.starts_with('(') {
                assert!(line.starts_with("(qr code of ") && line.matches(')').count() == 1);
            }
        }
    }

    #[test]
    fn a_file_of_settings_fills_the_boxes_of_the_qr_code_and_the_words_speak_every_language() {
        let s = Scratch::new("qr-config");
        let cfg = s.write(
            "q.cfg",
            "[qr]\nmodule_mm = 0.5\nline_mm = 0.25\npower_percent = 12\nspeed_mm_min = 800\npasses = 2\nmax_bytes = 30\nmax_version = 3\necc = Q\nmax_size_mm = 40\nmax_lines = 5000\noverscan_mm = 2\n",
        );
        let mut w = Window::new(Lang::En);
        assert!(w.load_config(&cfg));
        for (key, text) in [
            (Key::QrModule, "0.5"),
            (Key::QrLine, "0.25"),
            (Key::QrPower, "12"),
            (Key::QrSpeed, "800"),
            (Key::QrPasses, "2"),
            (Key::QrMaxBytes, "30"),
            (Key::QrMaxVersion, "3"),
            (Key::QrMaxSize, "40"),
            (Key::QrMaxLines, "5000"),
            (Key::QrOverscan, "2"),
        ] {
            assert_eq!(text_of(&w, key), text, "{key:?}");
        }
        assert_eq!(w.qr_ecc, QrEcc::Q);
        w.set_mode(Mode::Qr);
        w.set_qr_data("OK".to_string());
        assert!(w.compute());
        let g = &w.done.as_ref().unwrap().gcode;
        assert!(g.contains("S120 F800"), "{g}");
        for l in Lang::ALL {
            for m in [
                Msg::ModeQr,
                Msg::QrData,
                Msg::QrModuleMm,
                Msg::QrLineMm,
                Msg::QrMaxBytes,
                Msg::QrMaxVersion,
                Msg::QrMaxSize,
                Msg::QrMaxLines,
                Msg::QrEccLabel,
            ] {
                assert!(!m.tr(l).is_empty());
            }
            assert!(w.status.text(l).contains("21"), "{}", w.status.text(l));
        }
    }

    #[test]
    fn the_laser_power_box_makes_the_preview_tell_the_energy_and_the_mean_power() {
        let s = Scratch::new("watts");
        let burn = s.write(
            "burn.nc",
            "G21\nG90\nM4 S0\nG0 X0 Y0\nG1 X10 Y0 S500 F600\nS0\nM5\nM2\n",
        );
        let mut w = Window::new(Lang::En);
        // the power of the laser is not known: no energy
        assert_eq!(text_of(&w, Key::LaserWatts), "0");
        assert!(w.open_gcode(&burn));
        assert_eq!(w.energy_line(), None);
        assert_eq!(w.report.as_ref().unwrap().energy_j, None);
        // 10 W at half of the full power for the second that the 10 mm take: 5 J, 5 W on average
        set(&mut w, Key::LaserWatts, "10");
        assert!(w.compute());
        let r = w.report.as_ref().unwrap();
        assert!((r.energy_j.unwrap() - 5.0).abs() < 1e-9);
        assert!((r.mean_power_w.unwrap() - 5.0).abs() < 1e-9);
        assert_eq!(
            w.energy_line().unwrap(),
            "Energy 5.0 J from a laser of 10 W: 5.00 W on average over 1 s of burning"
        );
        // the same numbers as the command line gets from the same options
        let o = preview::Options {
            laser_watts: Some(10.0),
            s_max: Some(1000),
            ..preview::Options::default()
        };
        let direct = preview::analyse(&preview::read(&w.done.as_ref().unwrap().gcode), &o).unwrap();
        assert_eq!(direct.energy_j, r.energy_j);
        assert_eq!(direct.mean_power_w, r.mean_power_w);
        w.lang = Lang::Pt;
        assert!(w
            .energy_line()
            .unwrap()
            .starts_with("Energia 5.0 J de um laser de 10 W"));
        // a program that burns nothing has no energy
        let dry = s.write("dry.nc", "G21\nG90\nG0 X0 Y0\nG0 X5 Y5\nM2\n");
        w.lang = Lang::En;
        assert!(w.open_gcode(&dry));
        assert_eq!(
            w.energy_line().unwrap(),
            "Energy 0.0 J from a laser of 10 W: nothing burns"
        );
        // back to unknown
        set(&mut w, Key::LaserWatts, "0");
        assert!(w.compute());
        assert_eq!(w.energy_line(), None);
    }

    #[test]
    fn the_energy_is_told_for_what_the_window_works_out_too_and_a_bad_box_is_refused() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Text);
        w.set_words("A".to_string());
        set(&mut w, Key::LaserWatts, "5");
        assert!(w.compute());
        let line = w.energy_line().unwrap();
        assert!(
            line.starts_with("Energy ") && line.contains("from a laser of 5 W"),
            "{line}"
        );
        // a power that is not a number from 0 to 1000 names the box and works nothing out
        for text in ["", "x", "-1", "1000.5", "inf", "1e9"] {
            set(&mut w, Key::LaserWatts, text);
            assert!(!w.compute(), "{text}");
            assert_eq!(w.status, Status::BadValue(Msg::LaserWatts), "{text}");
        }
        set(&mut w, Key::LaserWatts, "1000");
        assert!(w.compute());
        // the settings file and a machine profile fill the box
        let s = Scratch::new("watts-config");
        let cfg = s.write(
            "w.cfg",
            "[machine]\nlaser_watts = 12.5\n[profile diode]\nlaser_watts = 7\n",
        );
        assert!(w.load_config(&cfg));
        assert_eq!(text_of(&w, Key::LaserWatts), "12.5");
        assert!(w.compute());
        assert!(w.energy_line().unwrap().contains("laser of 12.5 W"));
        assert!(w.apply_profile("diode"));
        assert_eq!(text_of(&w, Key::LaserWatts), "7");
        for l in Lang::ALL {
            for m in [Msg::LaserWatts, Msg::PreviewEnergy, Msg::PreviewEnergyNone] {
                assert!(!m.tr(l).is_empty());
            }
        }
    }

    #[test]
    fn the_focus_mode_burns_a_grid_of_powers_like_the_command_when_the_box_has_powers() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Focus);
        set(&mut w, Key::ZStep, "0.5");
        set(&mut w, Key::FocusLines, "4");
        assert!(!w.focus_powers_given());
        // no powers: the single test as before
        assert!(w.compute());
        let f = FocusSettings {
            z_start_mm: 0.0,
            z_step_mm: 0.5,
            steps: 4,
            length_mm: 10.0,
            spacing_mm: 2.0,
            feed_mm_min: 1000.0,
            power_percent: 30.0,
        };
        assert_eq!(
            w.done.as_ref().unwrap().gcode,
            focus_test(&f, 1000, 100.0).unwrap()
        );
        assert!(matches!(
            w.done.as_ref().unwrap().summary,
            Summary::Focused { lines: 4, .. }
        ));
        // powers: one column for each, the lines of the test once for each power
        set(&mut w, Key::FocusPowers, "10, 20,30");
        assert!(w.focus_powers_given());
        assert!(w.compute());
        let grid = focus_grid(&f, &[10.0, 20.0, 30.0], 1000, 100.0).unwrap();
        assert_eq!(w.done.as_ref().unwrap().gcode, grid);
        assert_eq!(
            w.done.as_ref().unwrap().summary,
            Summary::FocusGrid {
                rows: 4,
                powers: 3,
                length_mm: 10.0
            }
        );
        assert_eq!(
            w.status.text(Lang::En),
            "Focus grid: 4 rows, 3 powers, lines of 10 mm"
        );
        assert!(w
            .status
            .text(Lang::Pt)
            .starts_with("Grelha de focagem: 4 filas, 3 potências"));
        // 3 columns of 4 rows are 12 burning lines, and the head goes to a height once for the row
        assert_eq!(w.segs.iter().filter(|s| s.burn).count(), 12);
        assert_eq!(grid.matches("\nG0 Z").count(), 4 + 1);
        // the same header as the command, and the warning about Z stays
        assert!(!w.done.as_ref().unwrap().notes.is_empty());
        // the single power is not used while the grid is: a bad box there does not stop it
        set(&mut w, Key::FocusPower, "x");
        assert!(w.compute());
        set(&mut w, Key::FocusPowers, "");
        assert!(!w.compute());
        assert_eq!(w.status, Status::BadValue(Msg::Power));
    }

    #[test]
    fn the_focus_grid_refuses_what_the_command_refuses_and_names_the_box() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Focus);
        set(&mut w, Key::ZStep, "0.5");
        set(&mut w, Key::FocusPowers, "10,20");
        assert!(w.compute());
        // a list with a hole or a word in it
        for text in ["10,,20", "10,x", "10,"] {
            set(&mut w, Key::FocusPowers, text);
            assert!(!w.compute(), "{text}");
            assert_eq!(w.status, Status::BadValue(Msg::FocusPowers), "{text}");
        }
        // a power that is not more than 0 up to 100, over the limit of power, and too many powers
        for (text, reason) in [
            ("0", "more than 0"),
            ("101", "more than 0"),
            ("-5", "more than 0"),
        ] {
            set(&mut w, Key::FocusPowers, text);
            assert!(!w.compute(), "{text}");
            assert!(
                matches!(&w.status, Status::Failed(e) if e.contains(reason)),
                "{text}: {:?}",
                w.status
            );
        }
        set(&mut w, Key::FocusPowers, "10,20,30");
        set(&mut w, Key::MaxPower, "25");
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("a power of the focus grid")),
            "{:?}",
            w.status
        );
        set(&mut w, Key::MaxPower, "100");
        set(&mut w, Key::FocusPowers, "1,2,3,4,5,6,7,8,9,10,11");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("from 1 to 10")));
        set(&mut w, Key::FocusPowers, "1,2,3,4,5,6,7,8,9,10");
        assert!(w.compute());
        // the speed obeys the limit and the step of the height is still needed
        set(&mut w, Key::MaxSpeed, "500");
        assert!(!w.compute());
        set(&mut w, Key::MaxSpeed, "30000");
        set(&mut w, Key::ZStep, "0");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("focus step is needed")));
        for l in Lang::ALL {
            assert!(!Msg::FocusPowers.tr(l).is_empty());
            assert!(!Msg::FocusGridMade.tr(l).is_empty());
        }
    }

    /// The box of the passes that burn (the head also travels from the origin of the machine to the first mark).
    fn burn_box(w: &Window) -> Option<((f64, f64), (f64, f64))> {
        let mut lo = (f64::INFINITY, f64::INFINITY);
        let mut hi = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for s in w.segs.iter().filter(|s| s.burn) {
            for (x, y) in [(s.x0, s.y0), (s.x1, s.y1)] {
                lo = (lo.0.min(x), lo.1.min(y));
                hi = (hi.0.max(x), hi.1.max(y));
            }
        }
        (lo.0 <= hi.0).then_some((lo, hi))
    }

    #[test]
    fn the_marks_mode_burns_the_marks_like_the_command_and_says_what_it_made() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Marks);
        assert!(w.can_compute());
        // the boxes start from the settings of [marks]
        let d = MarksSettings::default();
        assert_eq!(text_of(&w, Key::MarksArm), d.arm_mm.to_string());
        assert_eq!(text_of(&w, Key::MarksPower), d.power_percent.to_string());
        assert_eq!(text_of(&w, Key::MarksPasses), d.passes.to_string());
        assert_eq!(w.marks_cross, d.centre_cross);
        set(&mut w, Key::MarksWidth, "40");
        set(&mut w, Key::MarksHeight, "20");
        set(&mut w, Key::OriginX, "10");
        set(&mut w, Key::OriginY, "5");
        assert!(w.compute());
        let m = qr::Machine {
            s_max: 1000,
            max_power_percent: 100.0,
            max_speed_mm_min: 30_000.0,
            bed_mm: None,
        };
        let direct = frame::marks_program((40.0, 20.0), (10.0, 5.0), &d, &m).unwrap();
        let done = w.done.as_ref().unwrap();
        assert_eq!(done.gcode, direct);
        assert_eq!(
            done.summary,
            Summary::MarksMade {
                width_mm: 40.0,
                height_mm: 20.0,
                arm_mm: 5.0,
                strokes: 4
            }
        );
        assert_eq!(
            w.status.text(Lang::En),
            "Positioning marks: 40.0 x 20.0 mm, arms of 5 mm, 4 strokes"
        );
        assert!(w
            .status
            .text(Lang::Pt)
            .starts_with("Marcas de posicionamento: 40.0 x 20.0 mm"));
        // an L at each corner: two arms each, burning only there
        assert_eq!(w.segs.iter().filter(|s| s.burn).count(), 8);
        assert_eq!(burn_box(&w), Some(((10.0, 5.0), (50.0, 25.0))));
        // the cross in the middle adds two strokes, and changing the switch makes the work stale
        w.set_marks_cross(true);
        assert!(w.stale);
        assert!(w.compute());
        assert_eq!(w.segs.iter().filter(|s| s.burn).count(), 10);
        let with_cross = MarksSettings {
            centre_cross: true,
            ..d
        };
        assert_eq!(
            w.done.as_ref().unwrap().gcode,
            frame::marks_program((40.0, 20.0), (10.0, 5.0), &with_cross, &m).unwrap()
        );
        assert!(matches!(
            w.done.as_ref().unwrap().summary,
            Summary::MarksMade { strokes: 6, .. }
        ));
        // the margin moves the marks outside of the rectangle
        set(&mut w, Key::MarksMargin, "2");
        assert!(w.compute());
        assert_eq!(burn_box(&w), Some(((8.0, 3.0), (52.0, 27.0))));
        // the program is written with the header of the command line, under the name offered
        assert_eq!(
            w.suggested_output_for(Job::ExportGcode),
            Some(PathBuf::from("marks.nc"))
        );
        let s = Scratch::new("marks-export");
        let out = s.0.join("marks.nc");
        assert!(w.export(&out));
        let text = fs::read_to_string(&out).unwrap();
        assert!(text.contains("; tools: laser, S 0-1000, positioning marks"));
        assert!(text.ends_with("M2\n"));
    }

    #[test]
    fn the_marks_mode_refuses_what_the_command_refuses_and_names_the_box() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Marks);
        assert!(w.compute());
        // an arm longer than half a side
        set(&mut w, Key::MarksArm, "30");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("arm_mm in [marks]")));
        set(&mut w, Key::MarksArm, "5");
        // a rectangle that is too small or too large
        for text in ["0.5", "1001"] {
            set(&mut w, Key::MarksWidth, text);
            assert!(!w.compute(), "{text}");
            assert!(
                matches!(&w.status, Status::Failed(e) if e.contains("each side must be from 1 to 1000"))
            );
        }
        set(&mut w, Key::MarksWidth, "50");
        // the limits of the machine hold over the power and the speed
        set(&mut w, Key::MaxPower, "5");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("the power of the marks")));
        set(&mut w, Key::MaxPower, "100");
        set(&mut w, Key::MaxSpeed, "500");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("the speed of the marks")));
        set(&mut w, Key::MaxSpeed, "30000");
        // marks outside of the bed
        w.settings.machine.bed_mm = Some((30.0, 30.0));
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("outside of the bed")));
        w.settings.machine.bed_mm = None;
        assert!(w.compute());
        // a box that is not a number, or not a whole number, says which one
        for (key, text, label) in [
            (Key::MarksWidth, "", Msg::MarksWidth),
            (Key::MarksHeight, "x", Msg::MarksHeight),
            (Key::MarksArm, "1,5", Msg::MarksArm),
            (Key::MarksPower, "", Msg::Power),
            (Key::MarksSpeed, "fast", Msg::Feed),
            (Key::MarksPasses, "2.5", Msg::Passes),
            (Key::MarksPasses, "21", Msg::Passes),
            (Key::MarksPasses, "0", Msg::Passes),
        ] {
            let before = text_of(&w, key);
            set(&mut w, key, text);
            assert!(!w.compute(), "{key:?} {text}");
            assert_eq!(w.status, Status::BadValue(label), "{key:?} {text}");
            set(&mut w, key, &before);
        }
        // a power of 0 or over 100, and a margin out of its range, are refused by the same checks as the file
        for (key, text, reason) in [
            (Key::MarksPower, "0", "marks power_percent"),
            (Key::MarksPower, "101", "the power of the marks"),
            (Key::MarksMargin, "51", "marks margin_mm"),
            (Key::MarksMargin, "-1", "marks margin_mm"),
            (Key::MarksSpeed, "0", "marks speed_mm_min"),
        ] {
            let before = text_of(&w, key);
            set(&mut w, key, text);
            assert!(!w.compute(), "{key:?} {text}");
            assert!(
                matches!(&w.status, Status::Failed(e) if e.contains(reason)),
                "{key:?} {text}: {:?}",
                w.status
            );
            set(&mut w, key, &before);
        }
    }

    #[test]
    fn a_file_of_settings_fills_the_boxes_of_the_marks_and_the_words_speak_every_language() {
        let s = Scratch::new("marks-config");
        let cfg = s.write(
            "k.cfg",
            "[marks]\narm_mm = 8\nmargin_mm = 2.5\npower_percent = 12\nspeed_mm_min = 1500\npasses = 2\ncentre_cross = on\n",
        );
        let mut w = Window::new(Lang::En);
        assert!(w.load_config(&cfg));
        for (key, text) in [
            (Key::MarksArm, "8"),
            (Key::MarksMargin, "2.5"),
            (Key::MarksPower, "12"),
            (Key::MarksSpeed, "1500"),
            (Key::MarksPasses, "2"),
        ] {
            assert_eq!(text_of(&w, key), text, "{key:?}");
        }
        assert!(w.marks_cross);
        w.set_mode(Mode::Marks);
        assert!(w.compute());
        let g = &w.done.as_ref().unwrap().gcode;
        assert!(g.contains("S120 F1500"), "{g}");
        assert!(
            g.contains("(positioning marks, 6 strokes, 2 passes)"),
            "{g}"
        );
        for l in Lang::ALL {
            for m in [
                Msg::ModeMarks,
                Msg::MarksWidth,
                Msg::MarksHeight,
                Msg::MarksArm,
                Msg::MarksCross,
            ] {
                assert!(!m.tr(l).is_empty());
            }
            assert!(w.status.text(l).contains("50.0"), "{}", w.status.text(l));
        }
    }

    #[test]
    fn the_barcode_mode_burns_the_data_like_the_command_and_says_what_it_made() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Barcode);
        assert!(w.can_compute());
        // the boxes start from the settings of [barcode]
        let d = BarcodeSettings::default();
        assert_eq!(text_of(&w, Key::BarcodeModule), d.module_mm.to_string());
        assert_eq!(text_of(&w, Key::BarcodeMaxChars), d.max_chars.to_string());
        assert_eq!(
            text_of(&w, Key::BarcodeMaxMinutes),
            d.max_minutes.to_string()
        );
        assert_eq!(w.barcode_mirror, d.mirror);
        // no data: nothing to encode
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("data of the barcode is empty")),
            "{:?}",
            w.status
        );
        w.set_barcode_data("EH3D-42".to_string());
        assert!(w.compute());
        let m = qr::Machine {
            s_max: 1000,
            max_power_percent: 100.0,
            max_speed_mm_min: 30_000.0,
            bed_mm: None,
        };
        let (g, code) = barcode::program("EH3D-42", (0.0, 0.0), &d, &m).unwrap();
        let done = w.done.as_ref().unwrap();
        assert_eq!(done.gcode, g);
        let width = barcode::width_modules(&code) as f64 * d.module_mm;
        assert_eq!(
            done.summary,
            Summary::BarcodeMade {
                chars: 7,
                set: 'B',
                width_mm: width,
                height_mm: 10.0
            }
        );
        assert_eq!(
            w.status.text(Lang::En),
            format!("Barcode: 7 characters, set B, {width:.1} x 10.0 mm")
        );
        assert!(w
            .status
            .text(Lang::Pt)
            .starts_with("Código de barras: 7 carateres, conjunto B"));
        // figures only go in the other set
        w.set_barcode_data("123456".to_string());
        assert!(w.stale);
        assert!(w.compute());
        assert!(matches!(
            w.done.as_ref().unwrap().summary,
            Summary::BarcodeMade { set: 'C', .. }
        ));
        // the mirror image is the one the command burns with --mirror
        w.set_barcode_data("EH3D-42".to_string());
        w.set_barcode_mirror(true);
        assert!(w.stale);
        assert!(w.compute());
        let mirrored = BarcodeSettings { mirror: true, ..d };
        assert_eq!(
            w.done.as_ref().unwrap().gcode,
            barcode::program("EH3D-42", (0.0, 0.0), &mirrored, &m)
                .unwrap()
                .0
        );
        // the bars are drawn, inside the width of the barcode, and the program is written with the header of the command line
        assert!(w.segs.iter().any(|s| s.burn));
        let (lo, hi) = w.bounds().unwrap();
        assert!(lo.0 >= -1e-9 && hi.0 <= width + 1e-9 && hi.1 <= 10.0 + 1e-9);
        assert_eq!(
            w.suggested_output_for(Job::ExportGcode),
            Some(PathBuf::from("barcode.nc"))
        );
        let s = Scratch::new("barcode-export");
        let out = s.0.join("barcode.nc");
        assert!(w.export(&out));
        let text = fs::read_to_string(&out).unwrap();
        assert!(text.contains("; tools: laser, S 0-1000, Code 128 barcode filled with lines"));
        assert!(text.ends_with("M2\n"));
        // the data is never in a comment of the program
        w.set_barcode_data("A) (B".to_string());
        assert!(w.compute());
        assert!(!w.done.as_ref().unwrap().gcode.contains("A) (B"));
        // the origin of the machine moves the barcode
        set(&mut w, Key::OriginX, "10");
        set(&mut w, Key::OriginY, "5");
        assert!(w.compute());
        let (lo, _) = w.bounds().unwrap();
        assert!(lo.0 >= 0.0);
        assert!(w
            .segs
            .iter()
            .filter(|s| s.burn)
            .all(|s| s.x0 >= 10.0 - 1e-9 && s.y0 >= 5.0 - 1e-9));
    }

    #[test]
    fn the_barcode_mode_refuses_what_does_not_fit_or_is_over_a_limit_and_names_the_box() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Barcode);
        w.set_barcode_data("AB12".to_string());
        assert!(w.compute());
        // more characters than the box allows
        set(&mut w, Key::BarcodeMaxChars, "3");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("max_chars")));
        set(&mut w, Key::BarcodeMaxChars, "20");
        // a barcode wider than the limit
        set(&mut w, Key::BarcodeMaxWidth, "20");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("max_width_mm")));
        set(&mut w, Key::BarcodeMaxWidth, "150");
        // a burning that takes too long, and a fill of too many moves
        set(&mut w, Key::BarcodeMaxMinutes, "1");
        set(&mut w, Key::BarcodeSpeed, "10");
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("max_minutes")),
            "{:?}",
            w.status
        );
        set(&mut w, Key::BarcodeSpeed, "1000");
        set(&mut w, Key::BarcodeMaxMinutes, "240");
        set(&mut w, Key::BarcodeMaxLines, "5");
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("max_lines")),
            "{:?}",
            w.status
        );
        set(&mut w, Key::BarcodeMaxLines, "100000");
        // the limits of the machine hold over the power and the speed
        set(&mut w, Key::MaxPower, "10");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("the power of the barcode")));
        set(&mut w, Key::MaxPower, "100");
        set(&mut w, Key::MaxSpeed, "500");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("the speed of the barcode")));
        set(&mut w, Key::MaxSpeed, "30000");
        // work outside of the bed
        w.settings.machine.bed_mm = Some((10.0, 10.0));
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("outside of the bed")));
        w.settings.machine.bed_mm = None;
        assert!(w.compute());
        // a character that is not printable is refused, and the data is not cut
        for data in ["a\tb", "caf\u{e9}", ""] {
            w.set_barcode_data(data.to_string());
            assert!(!w.compute(), "{data:?}");
            assert!(matches!(&w.status, Status::Failed(_)), "{data:?}");
        }
        w.set_barcode_data("AB12".to_string());
        // a box that is not a number or not a whole number says which one
        for (key, text, label) in [
            (Key::BarcodeModule, "", Msg::BarcodeModuleMm),
            (Key::BarcodeHeight, "x", Msg::BarcodeHeightMm),
            (Key::BarcodeLine, "0,1", Msg::QrLineMm),
            (Key::BarcodePasses, "2.5", Msg::Passes),
            (Key::BarcodePasses, "21", Msg::Passes),
            (Key::BarcodeMaxChars, "81", Msg::TextMaxChars),
            (Key::BarcodeMaxLines, "0", Msg::QrMaxLines),
            (Key::BarcodeMaxWidth, "-", Msg::BarcodeMaxWidth),
        ] {
            let before = text_of(&w, key);
            set(&mut w, key, text);
            assert!(!w.compute(), "{key:?} {text}");
            assert_eq!(w.status, Status::BadValue(label), "{key:?} {text}");
            set(&mut w, key, &before);
        }
        // a module out of its range and a line wider than the module are refused by the checks of the file
        for (key, text, reason) in [
            (Key::BarcodeModule, "0.05", "barcode module_mm"),
            (Key::BarcodeModule, "6", "barcode module_mm"),
            (Key::BarcodeLine, "0.5", "barcode line_mm"),
            (Key::BarcodeHeight, "0.5", "barcode height_mm"),
        ] {
            let before = text_of(&w, key);
            set(&mut w, key, text);
            assert!(!w.compute(), "{key:?} {text}");
            assert!(
                matches!(&w.status, Status::Failed(e) if e.contains(reason)),
                "{key:?} {text}: {:?}",
                w.status
            );
            set(&mut w, key, &before);
        }
    }

    #[test]
    fn a_file_of_settings_fills_the_boxes_of_the_barcode_and_the_words_speak_every_language() {
        let s = Scratch::new("barcode-config");
        let cfg = s.write(
            "b.cfg",
            "[barcode]\nmodule_mm = 0.5\nheight_mm = 12\nline_mm = 0.25\npower_percent = 35\nspeed_mm_min = 1500\npasses = 2\nmax_chars = 30\nmax_width_mm = 200\nmax_lines = 5000\nmax_minutes = 30\nmirror = on\n",
        );
        let mut w = Window::new(Lang::En);
        assert!(w.load_config(&cfg));
        for (key, text) in [
            (Key::BarcodeModule, "0.5"),
            (Key::BarcodeHeight, "12"),
            (Key::BarcodeLine, "0.25"),
            (Key::BarcodePower, "35"),
            (Key::BarcodeSpeed, "1500"),
            (Key::BarcodePasses, "2"),
            (Key::BarcodeMaxChars, "30"),
            (Key::BarcodeMaxWidth, "200"),
            (Key::BarcodeMaxLines, "5000"),
            (Key::BarcodeMaxMinutes, "30"),
        ] {
            assert_eq!(text_of(&w, key), text, "{key:?}");
        }
        assert!(w.barcode_mirror);
        w.set_mode(Mode::Barcode);
        w.set_barcode_data("OK".to_string());
        assert!(w.compute());
        let g = &w.done.as_ref().unwrap().gcode;
        assert!(g.contains("S350 F1500"), "{g}");
        for l in Lang::ALL {
            for m in [
                Msg::ModeBarcode,
                Msg::BarcodeData,
                Msg::BarcodeModuleMm,
                Msg::BarcodeHeightMm,
                Msg::BarcodeMaxWidth,
            ] {
                assert!(!m.tr(l).is_empty());
            }
            assert!(w.status.text(l).contains("12.0"), "{}", w.status.text(l));
        }
    }

    const EDIT_LIBRARY: &str = "# my materials\n\n[material Birch cut]\nnote = two passes\npower = 90\nspeed = 300\n\n; the photo one\n[material Birch photo]\npower = 30\nspeed = 3000\ndither = atkinson\n";

    fn draft_index(key: &str) -> usize {
        materials::KEYS.iter().position(|k| *k == key).unwrap()
    }

    #[test]
    fn a_material_is_edited_and_saved_in_its_place_and_the_rest_of_the_file_stays() {
        let s = Scratch::new("mat-edit");
        let lib = s.write("m.cfg", EDIT_LIBRARY);
        let mut w = Window::new(Lang::En);
        assert!(w.load_materials(&lib));
        assert!(w.material_edit("birch PHOTO"));
        let d = w.material_draft.clone().unwrap();
        assert_eq!(d.original.as_deref(), Some("Birch photo"));
        assert_eq!(d.values[draft_index("power")], "30");
        assert_eq!(d.values[draft_index("dither")], "atkinson");
        assert_eq!(d.values[draft_index("kerf")], "");
        // nothing is written until it is saved
        assert_eq!(fs::read_to_string(&lib).unwrap(), EDIT_LIBRARY);
        w.set_draft_value(draft_index("power"), "35.5".to_string());
        w.set_draft_value(draft_index("passes"), "2".to_string());
        w.set_draft_note("for the photos".to_string());
        assert!(w.material_save());
        assert_eq!(
            w.status.text(Lang::En),
            "Material Birch photo saved in m.cfg"
        );
        assert_eq!(
            fs::read_to_string(&lib).unwrap(),
            "# my materials\n\n[material Birch cut]\nnote = two passes\npower = 90\nspeed = 300\n\n; the photo one\n[material Birch photo]\nnote = for the photos\npower = 35.5\nspeed = 3000\npasses = 2\ndither = atkinson\n"
        );
        // the list is what the file says now
        let m = w.materials.as_ref().unwrap().find("Birch photo").unwrap();
        assert_eq!((m.power, m.passes), (Some(35.5), Some(2)));
        assert_eq!(w.materials.as_ref().unwrap().materials.len(), 2);
        // a new name takes its place and a second save replaces it again
        w.set_draft_name("Birch photo 2".to_string());
        assert!(w.material_save());
        assert!(w.material_save());
        assert_eq!(
            w.materials.as_ref().unwrap().names(),
            vec!["Birch cut", "Birch photo 2"]
        );
        let text = fs::read_to_string(&lib).unwrap();
        assert!(text.starts_with("# my materials\n\n[material Birch cut]\nnote = two passes\n"));
        assert!(text.contains("; the photo one\n[material Birch photo 2]\n"));
        assert_eq!(text.matches("[material").count(), 2);
        assert_eq!(
            w.status.text(Lang::Pt),
            "Material Birch photo 2 guardado em m.cfg"
        );
    }

    #[test]
    fn editing_a_material_keeps_its_verified_mark_and_its_own_limits_and_the_limits_still_hold() {
        let s = Scratch::new("mat-marks");
        let lib = s.write(
            "m.cfg",
            "[material Start]\nnote = a place to start\nverified = off\npower = 20\nspeed = 1000\nmax_power = 30\nmax_speed = 2000\n",
        );
        let mut w = Window::new(Lang::En);
        assert!(w.load_materials(&lib));
        assert!(w.material_edit("start"));
        w.set_draft_value(draft_index("power"), "25".to_string());
        assert!(w.material_save());
        let text = fs::read_to_string(&lib).unwrap();
        assert_eq!(
            text,
            "[material Start]\nnote = a place to start\nverified = off\npower = 25\nspeed = 1000\nmax_power = 30\nmax_speed = 2000\n"
        );
        let m = w.materials.as_ref().unwrap().find("Start").unwrap();
        assert_eq!(m.verified, Some(false));
        assert_eq!(m.max_power, Some(30.0));
        // a power over the ceiling of the material is refused and the file stays
        assert!(w.material_edit("Start"));
        w.set_draft_value(draft_index("power"), "31".to_string());
        assert!(!w.material_save());
        assert_eq!(fs::read_to_string(&lib).unwrap(), text);
    }

    #[test]
    fn a_material_that_is_out_of_range_or_cannot_be_written_is_refused_and_the_file_stays() {
        let s = Scratch::new("mat-refuse");
        let lib = s.write("m.cfg", EDIT_LIBRARY);
        let mut w = Window::new(Lang::En);
        assert!(w.load_materials(&lib));
        assert!(w.material_edit("Birch cut"));
        for (key, text) in [
            ("power", "150"),
            ("power", "0"),
            ("speed", "0.5"),
            ("speed", "fast"),
            ("passes", "2.5"),
            ("passes", "1001"),
            ("dither", "dots"),
            ("threshold", "300"),
            ("hatch_cross", "maybe"),
            ("gamma", "0"),
            ("dot", "6"),
        ] {
            let before = w.material_draft.clone();
            w.set_draft_value(draft_index(key), text.to_string());
            assert!(!w.material_save(), "{key} {text}");
            assert!(
                matches!(&w.status, Status::Failed(e) if e.starts_with(key)),
                "{key} {text}: {:?}",
                w.status
            );
            assert_eq!(
                fs::read_to_string(&lib).unwrap(),
                EDIT_LIBRARY,
                "{key} {text}"
            );
            w.material_draft = before;
        }
        // a name that is empty, has spaces around it, is another material's or is too long
        for name in ["", "  ", "Birch photo", "birch PHOTO", &"x".repeat(81)] {
            let before = w.material_draft.clone();
            w.set_draft_name(name.to_string());
            assert!(!w.material_save(), "{name:?}");
            assert!(matches!(&w.status, Status::Failed(_)), "{name:?}");
            assert_eq!(fs::read_to_string(&lib).unwrap(), EDIT_LIBRARY, "{name:?}");
            w.material_draft = before;
        }
        // a note that is too long
        w.set_draft_note("n".repeat(301));
        assert!(!w.material_save());
        assert!(matches!(&w.status, Status::Failed(e) if e.starts_with("note")));
        w.set_draft_note(String::new());
        // nothing is being edited, there is no library or the library is not text
        w.material_cancel();
        assert!(!w.material_save());
        let mut fresh = Window::new(Lang::En);
        fresh.material_new_from_boxes();
        fresh.set_draft_name("x".to_string());
        assert!(!fresh.material_save());
        assert!(matches!(&fresh.status, Status::Failed(e) if e.contains("no library")));
        let binary = s.0.join("b.cfg");
        let bytes = b"# caf\xe9\n[material A]\npower = 10\n".to_vec();
        fs::write(&binary, &bytes).unwrap();
        // a library that is not UTF-8 is refused when it is loaded, so it is never edited or rewritten
        assert!(!w.load_materials(&binary));
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("PHOENIX-LASER-TEXT-NOT-UTF8"))
        );
        assert_eq!(fs::read(&binary).unwrap(), bytes);
    }

    #[test]
    fn a_material_is_copied_made_from_the_boxes_and_deleted_after_a_second_press() {
        let s = Scratch::new("mat-copy");
        let lib = s.write("m.cfg", EDIT_LIBRARY);
        let mut w = Window::new(Lang::En);
        assert!(w.load_materials(&lib));
        // a copy has another name and is added at the end
        assert!(w.material_copy("Birch cut"));
        assert_eq!(w.material_draft.as_ref().unwrap().name, "Birch cut copy");
        assert!(w.material_draft.as_ref().unwrap().original.is_none());
        assert!(w.material_save());
        assert!(w.material_copy("Birch cut"));
        assert_eq!(w.material_draft.as_ref().unwrap().name, "Birch cut copy 2");
        assert!(!w.material_copy("nothing"));
        let text = fs::read_to_string(&lib).unwrap();
        assert!(text.starts_with(EDIT_LIBRARY.trim_end()), "{text}");
        assert!(
            text.ends_with(
                "\n\n[material Birch cut copy]\nnote = two passes\npower = 90\nspeed = 300\n"
            ),
            "{text}"
        );
        // a material made from the boxes takes their values
        set(&mut w, Key::Power, "33");
        set(&mut w, Key::Feed, "777");
        set(&mut w, Key::DotMm, "0.2");
        w.set_kind(Kind::Threshold);
        set(&mut w, Key::Threshold, "100");
        w.set_tone_invert(true);
        w.material_new_from_boxes();
        w.set_draft_name("Mine".to_string());
        assert!(w.material_save());
        let m = w.materials.as_ref().unwrap().find("mine").unwrap();
        assert_eq!(
            (m.power, m.speed, m.dot),
            (Some(33.0), Some(777.0), Some(0.2))
        );
        assert_eq!(
            (m.dither.as_deref(), m.threshold, m.invert, m.auto_level),
            (Some("threshold"), Some(100), Some(true), Some(false))
        );
        assert_eq!(m.passes, None);
        // the material is applied from the file like any other
        assert!(w.apply_material("Mine"));
        assert_eq!(text_of(&w, Key::Power), "33");
        // delete: the first press asks, the second removes, and anything done in between asks again
        let before = fs::read_to_string(&lib).unwrap();
        assert!(!w.material_delete("Birch photo"));
        assert_eq!(
            w.status,
            Status::MaterialDeleteAsk("Birch photo".to_string())
        );
        assert!(!w.status.is_problem());
        assert_eq!(fs::read_to_string(&lib).unwrap(), before);
        assert!(w.material_edit("Birch cut"));
        assert!(!w.material_delete("Birch photo"));
        assert_eq!(fs::read_to_string(&lib).unwrap(), before);
        assert!(w.material_delete("Birch photo"));
        assert_eq!(
            w.status.text(Lang::En),
            "Material Birch photo deleted from m.cfg"
        );
        assert_eq!(
            fs::read_to_string(&lib).unwrap(),
            materials::remove_text(&before, "Birch photo").unwrap()
        );
        assert!(w.materials.as_ref().unwrap().find("Birch photo").is_none());
        assert!(fs::read_to_string(&lib)
            .unwrap()
            .starts_with("# my materials\n\n[material Birch cut]\n"));
        // one that is not there is refused, and the one that was applied and goes away is not applied any more
        assert!(!w.material_delete("Birch photo"));
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("no material")));
        assert_eq!(w.material.as_deref(), Some("Mine"));
        assert!(!w.material_delete("Mine"));
        assert!(w.material_delete("Mine"));
        assert_eq!(w.material, None);
        // the material being edited goes with its deletion
        assert!(w.material_edit("Birch cut"));
        assert!(!w.material_delete("Birch cut"));
        assert!(w.material_delete("Birch cut"));
        assert!(w.material_draft.is_none());
    }

    #[test]
    fn a_new_library_is_made_in_a_file_that_is_not_there_and_never_over_one_that_is() {
        let s = Scratch::new("mat-new");
        let path = s.0.join("new.cfg");
        let mut w = Window::new(Lang::En);
        assert!(Job::NewMaterials.is_export());
        assert_eq!(Job::NewMaterials.extensions(), &["cfg"]);
        assert_eq!(
            w.suggested_output_for(Job::NewMaterials),
            Some(PathBuf::from("materials.cfg"))
        );
        assert!(w.run_job(Job::NewMaterials, &path));
        assert_eq!(w.materials.as_ref().unwrap().materials.len(), 0);
        assert_eq!(w.materials_path.as_deref(), Some(path.as_path()));
        // a first material goes in
        w.material_new_from_boxes();
        w.set_draft_name("First".to_string());
        assert!(w.material_save());
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# A library of materials"));
        assert!(
            text.contains("\n\n[material First]\npower = 50\nspeed = 3000\n"),
            "{text}"
        );
        // the file is not written over
        assert!(!w.create_materials(&path));
        assert!(matches!(&w.status, Status::Failed(_)));
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
        for l in Lang::ALL {
            assert!(!Job::NewMaterials.title().tr(l).is_empty());
            for m in [
                Msg::MaterialNewFile,
                Msg::MaterialNewFromBoxes,
                Msg::MaterialEdit,
                Msg::MaterialCopy,
                Msg::MaterialDelete,
                Msg::MaterialSave,
                Msg::MaterialName,
                Msg::MaterialNote,
                Msg::MaterialEditor,
            ] {
                assert!(!m.tr(l).is_empty());
            }
            assert!(Status::MaterialSaved("a".into(), "b.cfg".into())
                .text(l)
                .contains("b.cfg"));
            assert!(Status::MaterialDeleted("a".into(), "b.cfg".into())
                .text(l)
                .contains("b.cfg"));
            assert!(Status::MaterialDeleteAsk("birch".into())
                .text(l)
                .contains("birch"));
        }
    }

    fn sim_follower(sim: &server::sim::LaserSim) -> impl FnOnce(&str, &str) -> server::Follow {
        let sim = sim.clone();
        move |name, gcode| {
            let mut link = eh3d_serverclient::Settings::default();
            link.set("server_address", "10.0.0.2:18200").unwrap();
            link.set("server_token", "op").unwrap();
            link.set("server_machine", "laser-1").unwrap();
            link.set("server_retries", "0").unwrap();
            let conn = server::Conn::over(
                eh3d_serverclient::Client::new(link, Box::new(sim)),
                "laser-1",
                eh3d_serverclient::Lang::En,
            );
            server::Follow::start_over(conn, name.to_string(), gcode.to_string())
        }
    }

    fn sim_conn(sim: &server::sim::LaserSim) -> server::Conn {
        let mut link = eh3d_serverclient::Settings::default();
        link.set("server_address", "10.0.0.2:18200").unwrap();
        link.set("server_token", "op").unwrap();
        link.set("server_machine", "laser-1").unwrap();
        link.set("server_retries", "0").unwrap();
        server::Conn::over(
            eh3d_serverclient::Client::new(link, Box::new(sim.clone())),
            "laser-1",
            eh3d_serverclient::Lang::En,
        )
    }

    #[test]
    fn the_stop_reaches_a_machine_whose_job_the_window_did_not_start() {
        let sim = server::sim::LaserSim::new("op", "adm");
        sim.slow_jobs();
        sim_conn(&sim).send("other.nc", "G21\nG90\nM5\n").unwrap();
        let mut w = Window::new(Lang::En);
        assert!(!w.server_can_stop());
        let other = sim.clone();
        w.server_stop_with(move || server::MachineStop::start_over(move |_| sim_conn(&other)));
        wait_for(&w, |w| !w.server_stop_pending());
        assert!(sim.latched());
        assert!(w
            .server_lines()
            .contains(&Msg::MachineStopTaken.tr(Lang::En).to_string()));
    }

    #[test]
    fn the_window_says_where_the_jobs_of_the_machine_go() {
        for (real, said) in [
            (Some(true), Msg::ServerTargetReal),
            (Some(false), Msg::ServerTargetSimulated),
            (None, Msg::ServerTargetUnknown),
        ] {
            let sim = server::sim::LaserSim::new("op", "adm");
            if let Some(real) = real {
                sim.jobs_go_to_controller(real);
            }
            let mut w = Window::new(Lang::En);
            assert!(w.server_lines().is_empty());
            w.server_look_with(server::MachineLook::start_over(sim_conn(&sim)));
            wait_for(&w, |w| !w.server_look_pending());
            assert_eq!(w.server_lines(), [said.tr(Lang::En)], "{real:?}");
            // a look at another server is not told of this one
            w.settings.server.server_machine = "laser-2".to_string();
            assert!(w.server_lines().is_empty(), "{:?}", w.server_lines());
        }
    }

    #[test]
    fn a_job_that_runs_on_the_machine_is_offered_followed_and_stopped() {
        let sim = server::sim::LaserSim::new("op", "adm");
        sim.slow_jobs();
        let program = format!("G21\nG90\n{}", "M5\n".repeat(2000));
        sim_conn(&sim).send("other.nc", &program).unwrap();
        let mut w = Window::new(Lang::En);
        assert_eq!(w.server_job_elsewhere(), None);
        w.server_look_with(server::MachineLook::start_over(sim_conn(&sim)));
        wait_for(&w, |w| !w.server_look_pending());
        assert_eq!(w.server_job_elsewhere(), Some("w-1".to_string()));
        assert!(
            w.server_lines()
                .contains(&fill(Msg::ServerJobElsewhere.tr(Lang::En), &["w-1"])),
            "{:?}",
            w.server_lines()
        );
        let other = sim.clone();
        assert!(w.server_attach_with(|id| server::Follow::attach_over(
            sim_conn(&other),
            id.to_string()
        )));
        assert_eq!(w.server_job_elsewhere(), None);
        wait_for(&w, |w| {
            w.server_lines().iter().any(|l| l.starts_with("Job w-1:"))
        });
        assert!(w.server_active());
        w.server_stop();
        wait_for(&w, |w| !w.server_active());
        assert!(sim.latched());
        // the job that was followed is not offered again from the look made before
        assert_eq!(w.server_job_elsewhere(), None);
    }

    #[test]
    fn a_program_is_not_written_over_the_files_of_the_program() {
        let s = Scratch::new("own-files");
        let journal = s.write("jobs.log", "kept\n");
        let macros = s.write("macros.txt", "kept\n");
        let library = s.write("materials.ini", "kept\n");
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Calibrate);
        w.settings.journal.file = journal.to_string_lossy().into_owned();
        w.settings.macros_file = macros.to_string_lossy().into_owned();
        w.materials_path = Some(library.clone());
        for file in [&journal, &macros, &library] {
            // asking again changes nothing: it is not a file that can be replaced
            for _ in 0..2 {
                assert!(!w.export(file), "{:?}", w.status);
                assert!(matches!(w.status, Status::SameFile(_)), "{:?}", w.status);
                assert!(!w.save_objects(file), "{:?}", w.status);
                assert!(matches!(w.status, Status::SameFile(_)), "{:?}", w.status);
            }
            assert_eq!(fs::read_to_string(file).unwrap(), "kept\n");
        }
    }

    #[test]
    fn a_macro_is_sent_only_after_it_is_armed_and_only_once() {
        let dir = Scratch::new("macro");
        let macros = dir.0.join("macros.txt");
        fs::write(&macros, "Park = G0 X0 Y0 | M9\n").unwrap();
        let mut w = Window::new(Lang::En);
        let mut s = w.settings.clone();
        s.macros_file = macros.to_string_lossy().into_owned();
        w.apply_settings(s);
        assert_eq!(w.macro_note, None);
        assert_eq!(w.macro_list.len(), 1);
        let sim = server::sim::LaserSim::new("op", "adm");
        // not armed: nothing is started
        assert!(!w.send_macro_with(0, |_, _| panic!("sent without being armed")));
        w.macros_armed = true;
        assert!(!w.send_macro_with(1, |_, _| panic!("there is no second macro")));
        assert!(w.send_macro_with(0, sim_follower(&sim)), "{:?}", w.status);
        assert!(!w.macros_armed);
    }

    fn wait_for(w: &Window, what: impl Fn(&Window) -> bool) {
        for _ in 0..400 {
            if what(w) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        panic!("the server job did not get there: {:?}", w.server_lines());
    }

    #[test]
    fn the_program_of_the_window_is_sent_to_the_server_followed_and_stopped_with_the_emergency_stop(
    ) {
        let sim = server::sim::LaserSim::new("op", "adm");
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Text);
        w.set_words("OK".to_string());
        assert!(!w.server_configured());
        assert!(w.server_lines().is_empty());
        // the program is worked out and checked, and goes under the name it would be written with
        assert!(w.send_with(sim_follower(&sim)));
        assert_eq!(w.status, Status::ServerSent("text.nc".to_string()));
        assert_eq!(w.status.text(Lang::En), "Sent to the server as text.nc");
        assert_eq!(w.status.text(Lang::Es), "Enviado al servidor como text.nc");
        // a second program is not sent while the first is followed
        assert!(!w.send_with(sim_follower(&sim)));
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("followed already")));
        wait_for(&w, |w| !w.server_active());
        let lines = w.server_lines();
        assert!(lines[0].starts_with("Job w-1: done, 100 %"), "{lines:?}");
        w.lang = Lang::Es;
        assert!(w.server_lines()[0].starts_with("Trabajo w-1: done, 100 %"));
        w.lang = Lang::En;
        let bodies = sim.bodies();
        let made = bodies
            .iter()
            .find(|b| b.contains("\"kind\":\"gcode\""))
            .unwrap();
        assert!(
            made.contains("\"app\":\"laser\"") && made.contains("M2"),
            "{made}"
        );
        assert!(!sim.latched());
        // a new program goes, is held and then stopped with the emergency stop: the machine is latched and the window says so
        w.server_forget();
        let long = "AB CD EF GH IJ KL MN OP QR ST UV WX YZ 01 23 45 67 89";
        w.set_words(long.to_string());
        set(&mut w, Key::TextMaxMinutes, "1000");
        assert!(w.send_with(sim_follower(&sim)));
        w.server_pause();
        wait_for(&w, Window::server_held);
        w.server_stop();
        wait_for(&w, |w| !w.server_active());
        let lines = w.server_lines();
        assert!(lines.iter().any(|l| l.contains("cancelled")), "{lines:?}");
        assert!(
            lines
                .iter()
                .any(|l| l.contains("latched by the emergency stop")),
            "{lines:?}"
        );
        assert!(sim.latched());
        // the machine is latched, so the next program is refused by the follower with the reason
        w.server_forget();
        assert!(w.send_with(sim_follower(&sim)));
        wait_for(&w, |w| !w.server_active());
        let lines = w.server_lines();
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("Server: ") && l.contains("emergency stop")),
            "{lines:?}"
        );
    }

    #[test]
    fn an_order_the_server_refuses_leaves_the_job_followed_and_the_stop_working() {
        let sim = server::sim::LaserSim::new("op", "adm");
        sim.slow_jobs();
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Text);
        w.set_words("AB CD EF GH IJ KL MN OP QR ST UV WX YZ 01 23 45 67 89".to_string());
        set(&mut w, Key::TextMaxMinutes, "1000");
        assert!(w.send_with(sim_follower(&sim)));
        w.server_pause();
        wait_for(&w, Window::server_held);
        // a job that is held already is not held again: the server refuses it
        w.server_pause();
        wait_for(&w, |w| {
            w.server_lines().iter().any(|l| l.starts_with("Server: "))
        });
        assert!(w.server_active(), "{:?}", w.server_lines());
        w.server_stop();
        wait_for(&w, |w| !w.server_active());
        assert!(sim.latched());
        let lines = w.server_lines();
        assert!(
            !lines.iter().any(|l| l.starts_with("Server: ")),
            "{lines:?}"
        );
    }

    #[test]
    fn a_program_that_fails_the_check_or_waits_for_a_confirmation_is_not_sent() {
        let sim = server::sim::LaserSim::new("op", "adm");
        let called = std::cell::Cell::new(0);
        let start = |_: &str, _: &str| -> server::Follow {
            called.set(called.get() + 1);
            unreachable!("nothing is sent")
        };
        let mut w = Window::new(Lang::En);
        // a program that was opened to be seen is not sent unless the person says so
        let s = Scratch::new("server-preview");
        let nc = s.write("a.nc", "G21\nG90\nM4 S0\nG1 X5 S100 F500\nM5\nM2\n");
        assert!(w.open_gcode(&nc));
        assert!(!w.send_with(start));
        assert_eq!(w.status, Status::ServerOpenedRefused);
        // a frame that lights the laser is not sent until the person has confirmed it
        w.set_mode(Mode::Text);
        w.set_words("A".to_string());
        assert!(w.compute());
        w.mode = Mode::Frame;
        set(&mut w, Key::FramePilot, "3");
        assert!(!w.send_with(start));
        assert_ne!(w.status, Status::ServerSent(String::new()));
        // a program that fails the check (the full power is over) is refused with the reason, and the server sees nothing
        w.mode = Mode::Text;
        w.set_words("B".to_string());
        assert!(w.compute());
        w.done.as_mut().unwrap().gcode = "G21\nG90\nM4 S0\nG1 X5 S5000 F500\nM5\nM2\n".to_string();
        w.stale = false;
        assert!(!w.send_with(start));
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("not sent")),
            "{:?}",
            w.status
        );
        assert_eq!(called.get(), 0);
        assert!(sim.seen().is_empty());
        // the settings have no server, no token or a machine that cannot go in a request
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Text);
        w.set_words("A".to_string());
        assert!(!w.send_to_server());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("server_address")));
        w.settings.server.server_address = "10.0.0.2:18200".to_string();
        w.settings.server.server_machine = "laser-1".to_string();
        if std::env::var(server::TOKEN_ENV).is_err() {
            assert!(!w.send_to_server());
            assert!(
                matches!(&w.status, Status::Failed(e) if e.contains("server_token")),
                "{:?}",
                w.status
            );
        }
        assert!(w.server_configured());
        for l in Lang::ALL {
            for m in [
                Msg::SectionServer,
                Msg::ServerSend,
                Msg::ServerPause,
                Msg::ServerResume,
                Msg::ServerStop,
                Msg::ServerSending,
                Msg::ServerLatched,
            ] {
                assert!(!m.tr(l).is_empty());
            }
            assert!(Status::ServerSent("x.nc".into()).text(l).contains("x.nc"));
        }
    }

    #[test]
    fn the_words_of_a_material_are_the_kinds_of_dots_and_the_job_lists_its_files() {
        assert_eq!(Kind::from_word("FS"), Some(Kind::FloydSteinberg));
        assert_eq!(
            Kind::from_word(" floyd-steinberg "),
            Some(Kind::FloydSteinberg)
        );
        assert_eq!(Kind::from_word("atkinson"), Some(Kind::Atkinson));
        assert_eq!(Kind::from_word("ordered"), Some(Kind::Bayer));
        assert_eq!(Kind::from_word("threshold"), Some(Kind::Threshold));
        assert_eq!(Kind::from_word("halftone"), Some(Kind::Halftone));
        assert_eq!(Kind::from_word("dots"), None);
        assert_eq!(Job::OpenMaterials.extensions(), &["cfg"]);
        assert!(!Job::OpenMaterials.is_export());
        for l in Lang::ALL {
            assert!(!Job::OpenMaterials.title().tr(l).is_empty());
            assert!(Status::MaterialsLoaded("a.cfg".into(), 3)
                .text(l)
                .contains("a.cfg"));
            assert!(Status::MaterialApplied("birch".into())
                .text(l)
                .contains("birch"));
        }
        assert_eq!(
            Status::MaterialsLoaded("a.cfg".into(), 3).text(Lang::Es),
            "a.cfg: 3 material(es) cargado(s)"
        );
    }

    #[test]
    fn the_focus_test_needs_the_step_of_the_height_and_is_the_one_of_the_command_line() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Focus);
        assert!(w.can_compute());
        // which way is down depends on the machine: there is no default
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("focus step")),
            "{:?}",
            w.status
        );
        set(&mut w, Key::ZStep, "0.5");
        assert!(w.compute());
        let f = FocusSettings {
            z_step_mm: 0.5,
            ..FocusSettings::default()
        };
        let done = w.done.as_ref().unwrap();
        assert_eq!(done.gcode, focus_test(&f, 1000, 100.0).unwrap());
        assert_eq!(
            done.summary,
            Summary::Focused {
                lines: 9,
                length_mm: 10.0
            }
        );
        assert_eq!(w.status.text(Lang::En), "Focus test: 9 lines of 10 mm");
        assert_eq!(
            w.status.text(Lang::Es),
            "Prueba de enfoque: 9 líneas de 10 mm"
        );
        // the warning that the test moves Z is in the notes, in the language of the window
        assert_eq!(w.warnings, vec![Msg::FocusWarning.tr(Lang::En).to_string()]);
        // the lines are drawn: nine lines of 10 mm with the laser on
        assert_eq!(w.segs.iter().filter(|s| s.burn).count(), 9);
        assert!(w.bounds().is_some());
        // it is written with the header of the command line
        assert_eq!(
            w.suggested_output_for(Job::ExportGcode),
            Some(PathBuf::from("focus.nc"))
        );
        let s = Scratch::new("focus-export");
        let out = s.0.join("focus.nc");
        assert!(w.export(&out));
        let text = fs::read_to_string(&out).unwrap();
        assert!(text.contains("; tools: laser, S 0-1000, focus test (the head moves in Z)"));
        assert!(text.ends_with("M2\n"));
    }

    #[test]
    fn the_focus_test_obeys_the_limits_and_says_which_box_is_wrong() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Focus);
        set(&mut w, Key::ZStep, "0.5");
        set(&mut w, Key::MaxPower, "20");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("max_power_percent")));
        set(&mut w, Key::MaxPower, "100");
        set(&mut w, Key::MaxSpeed, "500");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("max_speed_mm_min")));
        set(&mut w, Key::MaxSpeed, "30000");
        set(&mut w, Key::ZStep, "far");
        assert!(!w.compute());
        assert_eq!(w.status, Status::BadValue(Msg::ZStep));
        set(&mut w, Key::ZStep, "0.5");
        set(&mut w, Key::FocusLines, "1");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("steps")));
        set(&mut w, Key::FocusLines, "2.5");
        assert!(!w.compute());
        assert_eq!(w.status, Status::BadValue(Msg::FocusLines));
        set(&mut w, Key::FocusLines, "9");
        set(&mut w, Key::FocusLength, "");
        assert!(!w.compute());
        assert_eq!(w.status, Status::BadValue(Msg::FocusLength));
        // a step that would take the head too far is refused by the same check as the command line
        set(&mut w, Key::FocusLength, "10");
        set(&mut w, Key::ZStep, "9");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("50 mm")));
    }

    #[test]
    fn a_file_of_settings_fills_the_boxes_of_the_focus_test() {
        let s = Scratch::new("focus-config");
        let cfg = s.write(
            "f.cfg",
            "[focus]\nz_start_mm = 2\nz_step_mm = -0.25\nsteps = 5\nlength_mm = 8\nspacing_mm = 3\nfeed_mm_min = 800\npower_percent = 12\n",
        );
        let mut w = Window::new(Lang::En);
        assert!(w.load_config(&cfg));
        for (key, text) in [
            (Key::ZStart, "2"),
            (Key::ZStep, "-0.25"),
            (Key::FocusLines, "5"),
            (Key::FocusLength, "8"),
            (Key::FocusSpacing, "3"),
            (Key::FocusFeed, "800"),
            (Key::FocusPower, "12"),
        ] {
            assert_eq!(text_of(&w, key), text, "{key:?}");
        }
        w.set_mode(Mode::Focus);
        assert!(w.compute());
        assert!(matches!(
            w.done.as_ref().unwrap().summary,
            Summary::Focused { lines: 5, .. }
        ));
        // the boxes start as the defaults of the settings
        let plain = Window::new(Lang::En);
        let d = FocusSettings::default();
        assert_eq!(text_of(&plain, Key::ZStep), format!("{}", d.z_step_mm));
        assert_eq!(text_of(&plain, Key::FocusLines), d.steps.to_string());
        assert_eq!(
            text_of(&plain, Key::FocusFeed),
            format!("{}", d.feed_mm_min)
        );
        assert_eq!(
            text_of(&plain, Key::FocusPower),
            format!("{}", d.power_percent)
        );
    }

    /// The frame that the command line writes for the same work, to compare with.
    fn frame_of(w: &Window, margin: f64, laps: u32, pilot_s: u32) -> String {
        let work = w.engrave_job().unwrap();
        let r =
            preview::analyse(&preview::read(&work.gcode), &preview::Options::default()).unwrap();
        let (lo, hi) = r.burn_bounds.or(r.bounds).unwrap();
        let (lo, hi) = frame::grow(lo, hi, margin);
        frame::gcode(
            &Frame {
                lo,
                hi,
                feed_mm_min: 3000.0,
                laps,
                s_max: 1000,
                pilot_s,
            },
            None,
        )
        .unwrap()
    }

    #[test]
    fn the_frame_of_the_work_is_traced_with_the_laser_off_like_the_command_line_does() {
        let (_s, mut w) = ready("frame");
        w.set_mode(Mode::Frame);
        assert!(w.can_compute());
        assert!(!w.needs_confirmation());
        assert!(w.compute());
        let done = w.done.as_ref().unwrap();
        assert_eq!(done.gcode, frame_of(&w, 0.0, 1, 0));
        // nothing sets a power or turns the spindle on
        assert!(!done.gcode.contains(" S") && !done.gcode.contains("M3"));
        assert_eq!(done.tools, "laser OFF, frame of the work");
        let Summary::Framed {
            width_mm,
            height_mm,
            laps,
            pilot_percent,
        } = done.summary
        else {
            panic!("{:?}", done.summary)
        };
        assert!(width_mm > 0.0 && height_mm > 0.0);
        assert_eq!((laps, pilot_percent), (1, 0.0));
        assert!(w.status.text(Lang::En).ends_with("1 lap(s), laser off"));
        assert!(w.status.text(Lang::De).ends_with("1 Runde(n), Laser aus"));
        // the margin and the laps change the rectangle and the trace
        set(&mut w, Key::FrameMargin, "2");
        set(&mut w, Key::FrameLaps, "2");
        assert!(w.compute());
        assert_eq!(w.done.as_ref().unwrap().gcode, frame_of(&w, 2.0, 2, 0));
        // the name offered and the header
        assert_eq!(
            w.suggested_output_for(Job::ExportGcode),
            Some(PathBuf::from("frame.nc"))
        );
    }

    #[test]
    fn a_frame_that_lights_the_laser_needs_the_confirmation_of_the_person_every_time() {
        let (s, mut w) = ready("frame-pilot");
        w.set_mode(Mode::Frame);
        set(&mut w, Key::FramePilot, "2");
        // asking for a light is not enough: nothing is worked out, nothing is written
        assert!(w.needs_confirmation());
        assert!(!w.compute());
        assert_eq!(w.status, Status::NeedConfirm);
        assert!(w.status.is_problem());
        assert!(w.done.is_none());
        let out = s.0.join("frame.nc");
        assert!(!w.export(&out));
        assert!(!out.exists());
        // the person confirms: the laser is lit weakly with M3 and turned off with M5 before the end
        w.pilot_confirmed = true;
        assert!(!w.needs_confirmation());
        assert!(w.compute());
        let done = w.done.as_ref().unwrap();
        assert_eq!(done.gcode, frame_of(&w, 0.0, 1, 20));
        assert!(
            done.gcode.contains("M3 S0\n")
                && done.gcode.contains(" S20\n")
                && done.gcode.contains("M5\nM2\n")
        );
        assert!(done.tools.contains("pilot power of S20"));
        assert!(w.status.text(Lang::En).ends_with("laser ON at 2 %"));
        assert!(w.status.text(Lang::Pt).ends_with("laser LIGADO a 2 %"));
        // the confirmation does not survive a change of any box...
        set(&mut w, Key::FrameMargin, "1");
        assert!(!w.pilot_confirmed && w.needs_confirmation() && w.stale);
        w.pilot_confirmed = true;
        assert!(w.compute());
        // ...nor a change of mode...
        w.set_mode(Mode::Engrave);
        w.set_mode(Mode::Frame);
        assert!(!w.pilot_confirmed && w.needs_confirmation());
        // ...nor writing the file: the next one is confirmed again
        w.pilot_confirmed = true;
        assert!(w.export(&out));
        assert!(!w.pilot_confirmed);
        assert!(fs::read_to_string(&out).unwrap().contains(" S20\n"));
        let again = s.0.join("again.nc");
        assert!(!w.export(&again));
        assert_eq!(w.status, Status::NeedConfirm);
        assert!(!again.exists());
    }

    #[test]
    fn the_pilot_power_of_the_frame_obeys_the_cap_the_limit_and_the_bed() {
        let (s, mut w) = ready("frame-caps");
        w.set_mode(Mode::Frame);
        let confirm = |w: &mut Window| w.pilot_confirmed = true;
        // the cap of [frame] is 5 % unless the settings file says another
        set(&mut w, Key::FramePilot, "6");
        confirm(&mut w);
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("max_pilot_percent")));
        let cfg = s.write(
            "cap.cfg",
            "[frame]\nmax_pilot_percent = 10\npilot_percent = 8\n",
        );
        assert!(w.load_config(&cfg));
        // a pilot power in the file is only shown in the box: the laser still needs the confirmation
        assert_eq!(text_of(&w, Key::FramePilot), "8");
        assert!(w.needs_confirmation());
        confirm(&mut w);
        assert!(w.compute());
        // the limit of power of the machine is over the cap
        set(&mut w, Key::MaxPower, "5");
        confirm(&mut w);
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("max_power_percent")));
        set(&mut w, Key::MaxPower, "100");
        // a pilot power that rounds to nothing is an error and not a laser that stays off
        set(&mut w, Key::FramePilot, "0.01");
        confirm(&mut w);
        assert!(!w.compute());
        // a negative pilot power, a pilot power that is not a number
        set(&mut w, Key::FramePilot, "-1");
        confirm(&mut w);
        assert!(!w.compute());
        set(&mut w, Key::FramePilot, "dim");
        assert!(!w.needs_confirmation());
        assert!(!w.compute());
        assert_eq!(w.status, Status::BadValue(Msg::PilotPower));
        // the speed obeys the limit of speed
        set(&mut w, Key::FramePilot, "0");
        set(&mut w, Key::MaxSpeed, "1000");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("max_speed_mm_min")));
        set(&mut w, Key::MaxSpeed, "30000");
        // a frame that does not fit the bed of the settings file is refused
        let small = s.write("bed.cfg", "[machine]\nbed_x_mm = 1\nbed_y_mm = 1\n");
        assert!(w.load_config(&small));
        set(&mut w, Key::FrameMargin, "2");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("outside of the bed")));
        // laps and margin out of range
        let (_s2, mut v) = ready("frame-laps");
        v.set_mode(Mode::Frame);
        set(&mut v, Key::FrameLaps, "0");
        assert!(!v.compute());
        set(&mut v, Key::FrameLaps, "21");
        assert!(!v.compute());
        set(&mut v, Key::FrameLaps, "1");
        set(&mut v, Key::FrameMargin, "101");
        assert!(!v.compute());
    }

    #[test]
    fn the_frame_follows_the_picture_or_the_drawing_that_was_opened_last() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Frame);
        assert!(!w.can_compute());
        assert_eq!(w.framed_mode(), None);
        assert!(!w.compute());
        assert_eq!(w.status, Status::NeedImage);
        let s = Scratch::new("frame-which");
        let pic = s.write("pic.pgm", PICTURE);
        let part = s.write("part.svg", DRAWING);
        // a drawing alone is framed as a drawing: the square of 20 mm
        assert!(w.open_vector(&part));
        w.set_mode(Mode::Frame);
        assert_eq!(w.framed_mode(), Some(Mode::Cut));
        assert!(w.compute());
        let Summary::Framed {
            width_mm,
            height_mm,
            ..
        } = w.done.as_ref().unwrap().summary
        else {
            panic!()
        };
        assert!((width_mm - 20.0).abs() < 1e-6 && (height_mm - 20.0).abs() < 1e-6);
        // a picture opened after it is the work now
        assert!(w.open_image(&pic));
        set(&mut w, Key::WidthMm, "0.8");
        w.set_mode(Mode::Frame);
        assert_eq!(w.framed_mode(), Some(Mode::Engrave));
        assert!(w.compute());
        let Summary::Framed { width_mm, .. } = w.done.as_ref().unwrap().summary else {
            panic!()
        };
        assert!(width_mm < 2.0);
        // choosing cutting again goes back to the drawing
        w.set_mode(Mode::Cut);
        w.set_mode(Mode::Frame);
        assert_eq!(w.framed_mode(), Some(Mode::Cut));
    }

    #[test]
    fn a_program_is_opened_to_be_seen_and_is_never_written_again() {
        let (s, mut w) = ready("gcode-open");
        let out = s.0.join("work.nc");
        assert!(w.export(&out));
        let text = fs::read_to_string(&out).unwrap();
        let mut v = Window::new(Lang::En);
        assert!(v.open_gcode(&out));
        assert_eq!(v.mode, Mode::Preview);
        assert_eq!(v.current_name().as_deref(), Some("work.nc"));
        assert!(v.has_work() && v.can_compute() && !v.can_export());
        let done = v.done.as_ref().unwrap();
        assert_eq!(done.gcode, text);
        let r = preview::analyse(
            &preview::read(&text),
            &preview::Options {
                s_max: Some(1000),
                ..preview::Options::default()
            },
        )
        .unwrap();
        assert_eq!(
            done.summary,
            Summary::Previewed {
                moves: r.moves,
                burn_mm: r.burn_mm,
                travel_mm: r.travel_mm,
                seconds: r.seconds
            }
        );
        // the path is drawn, with the burning passes in it
        assert!(v.segs.iter().any(|s| s.burn));
        assert!(v.bounds().is_some());
        // the lines of the preview: what the program does
        let lines = v.preview_lines();
        assert_eq!(lines.len(), 1 + r.notes.len());
        assert!(
            lines[0].starts_with(&format!("{} moves, ", r.moves)),
            "{lines:?}"
        );
        assert!(lines[0].contains(&preview::clock(r.seconds)));
        assert_eq!(v.status.text(Lang::En), lines[0]);
        // it is not written again, and no name is offered
        let copy = s.0.join("copy.nc");
        assert!(!v.export(&copy));
        assert_eq!(v.status, Status::NothingToWrite);
        assert!(!copy.exists());
        assert_eq!(v.suggested_output_for(Job::ExportGcode), None);
        // the folder of the program is where the window of files starts
        assert_eq!(v.work_folder().as_deref(), Some(s.0.as_path()));
        // opened by dropping it, by the extension
        let mut d = Window::new(Lang::En);
        assert!(d.open_dropped(&out));
        assert_eq!(d.mode, Mode::Preview);
        // a picture opened after it takes the window back to engraving
        let pic = s.0.join("pic.pgm");
        assert!(d.open_dropped(&pic));
        assert_eq!(d.mode, Mode::Engrave);
        // the program stays open for when the person comes back to it
        assert!(d.program.is_some());
    }

    #[test]
    fn a_program_that_looks_dangerous_is_opened_with_its_notes() {
        let s = Scratch::new("gcode-danger");
        let p = s.write(
            "bad.nc",
            "G21\nG90\nG0 X0 Y0\nM3 S500\nG0 X10 Y0\nG1 X20 Y0\nG1 X30 Y0 F100 S2000\nM2\n",
        );
        let mut w = Window::new(Lang::En);
        assert!(w.open_gcode(&p));
        assert!(
            w.warnings.iter().any(|n| n.contains("rapid move")),
            "{:?}",
            w.warnings
        );
        assert!(w.warnings.iter().any(|n| n.contains("no feed")));
        assert!(w
            .warnings
            .iter()
            .any(|n| n.contains("above the full power")));
        let lines = w.preview_lines();
        assert_eq!(lines.len(), 1 + w.warnings.len());
        // the full power of the box decides what is above it
        set(&mut w, Key::SMax, "5000");
        assert!(w.compute());
        assert!(!w
            .warnings
            .iter()
            .any(|n| n.contains("above the full power")));
    }

    #[test]
    fn a_file_that_is_not_a_program_is_refused_and_what_was_open_stays() {
        let s = Scratch::new("gcode-junk");
        let good = s.write(
            "good.nc",
            "G21\nG90\nF1000\nG0 X0 Y0\nM3 S100\nG1 X10 Y0\nM5\nM2\n",
        );
        let junk = s.write("junk.nc", "this is not a program\n");
        let mut w = Window::new(Lang::En);
        // nothing open: the window stays as it was
        assert!(!w.open_gcode(&junk));
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("no move")));
        assert_eq!(w.mode, Mode::Engrave);
        assert!(w.program.is_none());
        assert!(!w.open_gcode(Path::new("/no/such/folder/a.nc")));
        // a program open: it stays
        assert!(w.open_gcode(&good));
        assert!(!w.open_gcode(&junk));
        assert_eq!(w.mode, Mode::Preview);
        assert_eq!(w.program.as_ref().unwrap().name, "good.nc");
        assert!(w.done.is_some() && !w.segs.is_empty());
        // a picture is open, then a program fails: the window goes back to the picture
        let (_s2, mut v) = ready("gcode-junk-pic");
        assert!(!v.open_gcode(&junk));
        assert_eq!(v.mode, Mode::Engrave);
        assert!(v.compute());
    }

    #[test]
    fn the_preview_of_the_work_counts_it_and_warns_when_it_goes_outside_the_bed() {
        let (s, mut w) = ready("preview-work");
        assert!(w.preview_lines().is_empty());
        assert!(w.compute());
        let lines = w.preview_lines();
        assert!(
            lines[0].contains(" moves, ") && lines[0].contains("burnt"),
            "{lines:?}"
        );
        assert_eq!(lines.len(), 1);
        // the time counts the corners: a lower acceleration takes longer
        let quick = w.report.as_ref().unwrap().seconds;
        set(&mut w, Key::Accel, "10");
        assert!(w.compute());
        assert!(w.report.as_ref().unwrap().seconds > quick);
        // a bed that is smaller than the work
        let cfg = s.write("bed.cfg", "[machine]\nbed_x_mm = 1\nbed_y_mm = 1\n");
        assert!(w.load_config(&cfg));
        set(&mut w, Key::WidthMm, "5");
        assert!(w.compute());
        assert!(
            w.preview_lines()
                .iter()
                .any(|n| n.contains("outside of the bed")),
            "{:?}",
            w.preview_lines()
        );
        // without a result there is nothing to say
        let fresh = Window::new(Lang::En);
        assert!(fresh.preview_lines().is_empty());
    }

    #[test]
    fn the_words_of_the_preview_speak_every_language() {
        let done = Status::Done(Summary::Previewed {
            moves: 12,
            burn_mm: 34.4,
            travel_mm: 5.0,
            seconds: 65.0,
        });
        assert_eq!(
            done.text(Lang::En),
            "12 moves, 34 mm burnt, 5 mm of travel, about 1 min 05 s"
        );
        assert_eq!(
            done.text(Lang::De),
            "12 Bewegungen, 34 mm gebrannt, 5 mm Leerfahrt, etwa 1 min 05 s"
        );
        for l in Lang::ALL {
            assert!(done.text(l).contains("12") && done.text(l).contains("1 min 05 s"));
            assert!(!Status::NothingToWrite.text(l).is_empty());
            assert!(!Job::OpenGcode.title().tr(l).is_empty());
            assert!(Status::NothingToWrite.is_problem());
        }
        assert!(Job::OpenGcode.extensions().contains(&"nc"));
        assert!(!Job::OpenGcode.is_export());
    }

    /// Two dark dots in a white picture: two contours.
    const TWO_DOTS: &str =
        "P2\n5 3\n255\n255 255 255 255 255\n255 0 255 0 255\n255 255 255 255 255\n";

    /// A window with the picture of the two dots open, 5 mm wide, in the mode of the outline.
    fn tracing(tag: &str) -> (Scratch, Window) {
        let s = Scratch::new(tag);
        let p = s.write("dots.pgm", TWO_DOTS);
        let mut w = Window::new(Lang::En);
        assert!(w.open_image(&p));
        set(&mut w, Key::WidthMm, "5");
        w.set_mode(Mode::Trace);
        (s, w)
    }

    #[test]
    fn the_outline_is_cut_like_the_command_line_cuts_it() {
        let (_s, mut w) = tracing("trace-same");
        assert!(w.can_compute() && w.can_export());
        assert!(w.compute());
        let img = from_bytes(TWO_DOTS.as_bytes()).unwrap();
        let drawing =
            trace::trace(&img, 5.0, &TraceSettings::default(), w.settings.read.limits).unwrap();
        let mut s = Settings::default();
        s.machine.s_max = 1000;
        let mut p = s.params_for(trace::LAYER);
        p.mode = LayerMode::Cut;
        p.power_percent = 50.0;
        p.speed_mm_min = 3000.0;
        s.layers = vec![(trace::LAYER.to_string(), p)];
        let expected = plan_cut(&drawing, &s).unwrap();
        let done = w.done.as_ref().unwrap();
        assert_eq!(done.gcode, expected.gcode);
        let Summary::Traced {
            contours,
            points,
            cut_mm,
            engrave_mm,
            ..
        } = done.summary
        else {
            panic!("{:?}", done.summary)
        };
        assert_eq!(contours, 2);
        assert!(points >= 6 && cut_mm > 0.0 && engrave_mm == 0.0);
        assert!(!w.segs.is_empty() && !w.stale);
        assert_eq!(w.current_name().as_deref(), Some("dots.pgm"));
        assert_eq!(
            w.suggested_output_for(Job::ExportGcode)
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())),
            Some("dots.nc".to_string())
        );
        assert!(done.source.as_ref().is_some_and(|(n, _)| n == "dots.pgm"));
    }

    #[test]
    fn the_outline_can_be_filled_with_lines_and_the_light_part_can_be_the_ink() {
        let (_s, mut w) = tracing("trace-fill");
        assert!(w.compute());
        let cut = w.done.as_ref().unwrap().gcode.clone();
        w.set_trace_engrave(true);
        assert!(w.stale);
        assert!(w.compute());
        let Summary::Traced {
            cut_mm, engrave_mm, ..
        } = w.done.as_ref().unwrap().summary
        else {
            panic!()
        };
        assert!(engrave_mm > 0.0 && cut_mm == 0.0);
        assert_ne!(w.done.as_ref().unwrap().gcode, cut);
        // the light part of the picture is the ink: one contour round the paper instead of two round the dots
        w.set_trace_engrave(false);
        w.set_trace_invert(true);
        assert!(w.compute());
        let Summary::Traced { contours, .. } = w.done.as_ref().unwrap().summary else {
            panic!()
        };
        assert_ne!(contours, 2);
        // a threshold under every grey level leaves no ink at all
        w.set_trace_invert(false);
        set(&mut w, Key::TraceThreshold, "0");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(_)), "{:?}", w.status);
    }

    #[test]
    fn the_outline_obeys_the_limits_of_power_and_speed_and_of_the_picture() {
        let (_s, mut w) = tracing("trace-limits");
        set(&mut w, Key::MaxPower, "40");
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("max_power_percent")),
            "{:?}",
            w.status
        );
        assert_eq!(text_of(&w, Key::Power), "50");
        set(&mut w, Key::MaxPower, "100");
        set(&mut w, Key::MaxSpeed, "2000");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("max_speed_mm_min")));
        set(&mut w, Key::MaxSpeed, "30000");
        // the limits of the picture are the ones of [trace]: more contours than allowed is an error
        w.settings.trace.max_contours = 1;
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("max_contours")),
            "{:?}",
            w.status
        );
        w.settings.trace.max_contours = TraceSettings::default().max_contours;
        assert!(w.compute());
        // a box that is not valid says which
        for (key, bad, label) in [
            (Key::TraceThreshold, "256", Msg::Threshold),
            (Key::TraceThreshold, "1.5", Msg::Threshold),
            (Key::TraceSimplify, "x", Msg::TraceSimplify),
            (Key::TraceMinArea, "", Msg::TraceMinArea),
            (Key::WidthMm, "0", Msg::WidthMm),
            (Key::WidthMm, "5001", Msg::WidthMm),
        ] {
            let (_s2, mut v) = tracing("trace-bad");
            set(&mut v, key, bad);
            assert!(!v.compute(), "{bad}");
            assert_eq!(v.status, Status::BadValue(label), "{bad}");
        }
        // a value out of its range is refused by the same rule as the file of settings
        let (_s3, mut v) = tracing("trace-range");
        set(&mut v, Key::TraceSimplify, "9");
        assert!(!v.compute());
        assert!(matches!(&v.status, Status::Failed(e) if e.contains("simplify_mm")));
    }

    #[test]
    fn the_outline_needs_a_picture_and_keeps_its_mode_when_another_picture_is_opened() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Trace);
        assert!(!w.can_compute());
        assert!(!w.compute());
        assert_eq!(w.status, Status::NeedImage);
        let (s, mut v) = tracing("trace-keep");
        assert!(v.compute());
        let again = s.write("again.pgm", TWO_DOTS);
        assert!(v.open_image(&again));
        assert_eq!(v.mode, Mode::Trace);
        assert_eq!(v.work_mode, Mode::Trace);
        assert!(v.done.is_none() && v.segs.is_empty());
        assert!(v.compute());
        // a picture opened in the other modes still goes to engraving
        let (_s4, mut e) = ready("trace-other");
        assert_eq!(e.mode, Mode::Engrave);
        assert_eq!(e.work_mode, Mode::Engrave);
        e.set_mode(Mode::Trace);
        assert_eq!(e.work_mode, Mode::Trace);
    }

    #[test]
    fn the_frame_follows_the_outline_when_that_is_the_work() {
        let (_s, mut w) = tracing("trace-frame");
        w.set_mode(Mode::Frame);
        assert_eq!(w.framed_mode(), Some(Mode::Trace));
        assert!(w.compute());
        let Summary::Framed {
            width_mm,
            height_mm,
            pilot_percent,
            ..
        } = w.done.as_ref().unwrap().summary
        else {
            panic!()
        };
        // the box of the two dots, not the box of the whole picture
        assert!(width_mm > 2.0 && width_mm < 5.0, "{width_mm}");
        assert!(height_mm > 0.0 && height_mm < 3.0);
        assert_eq!(pilot_percent, 0.0);
        assert!(!w.done.as_ref().unwrap().gcode.contains("M3"));
    }

    #[test]
    fn a_file_of_settings_fills_the_boxes_of_the_outline() {
        let s = Scratch::new("trace-cfg");
        let cfg = s.write(
            "t.cfg",
            "[trace]\nthreshold = 90\ninvert = on\nsimplify_mm = 0.1\nmin_area_mm2 = 1\nmax_contours = 7\n",
        );
        let mut w = Window::new(Lang::En);
        assert!(w.load_config(&cfg));
        assert_eq!(text_of(&w, Key::TraceThreshold), "90");
        assert_eq!(text_of(&w, Key::TraceSimplify), "0.1");
        assert_eq!(text_of(&w, Key::TraceMinArea), "1");
        assert!(w.trace_invert);
        assert_eq!(w.settings.trace.max_contours, 7);
        // the defaults of the boxes are the ones of the settings
        let plain = Window::new(Lang::En);
        let d = TraceSettings::default();
        assert_eq!(
            text_of(&plain, Key::TraceThreshold),
            d.threshold.to_string()
        );
        assert_eq!(
            text_of(&plain, Key::TraceSimplify),
            format!("{}", d.simplify_mm)
        );
        assert_eq!(
            text_of(&plain, Key::TraceMinArea),
            format!("{}", d.min_area_mm2)
        );
        assert!(!plain.trace_invert && !plain.trace_engrave);
    }

    #[test]
    fn the_words_of_the_outline_speak_every_language() {
        let done = Status::Done(Summary::Traced {
            contours: 2,
            points: 17,
            cut_mm: 12.4,
            engrave_mm: 0.0,
            seconds: 9.0,
        });
        assert_eq!(
            done.text(Lang::En),
            "Outline: 2 contours of 17 points, 12 mm cut, 0 mm engraved, 9 s"
        );
        for l in Lang::ALL {
            let text = done.text(l);
            assert!(text.contains("17") && text.contains("12"), "{text}");
            assert!(!Msg::ModeTrace.tr(l).is_empty() && !Msg::SectionTrace.tr(l).is_empty());
        }
        assert_ne!(done.text(Lang::De), done.text(Lang::En));
    }

    /// Two machines in one file: a diode laser that is chosen by the file, and a CO2 laser that leaves out the travel and the speed.
    const TWO_MACHINES: &str = "[machine]\ns_max = 255\nbed_x_mm = 100\nbed_y_mm = 100\nprofile = Diode\n\
        [profile diode]\ntravel_x_mm = 400\ntravel_y_mm = 300\nmax_power_percent = 80\nmax_speed_mm_min = 6000\ns_max = 1000\nlaser_watts = 10\n\
        [profile CO2]\ns_max = 100\nmax_power_percent = 90\n";

    #[test]
    fn the_profile_of_the_settings_file_is_the_machine_and_the_boxes_show_it() {
        let s = Scratch::new("profile-file");
        let cfg = s.write("m.cfg", TWO_MACHINES);
        let mut w = Window::new(Lang::En);
        assert!(w.profile_names().is_empty());
        assert!(w.load_config(&cfg));
        assert_eq!(w.profile_names(), vec!["diode", "co2"]);
        assert_eq!(w.settings.profile.as_deref(), Some("diode"));
        assert_eq!(text_of(&w, Key::SMax), "1000");
        assert_eq!(text_of(&w, Key::MaxPower), "80");
        assert_eq!(text_of(&w, Key::MaxSpeed), "6000");
        assert_eq!(w.settings.machine.bed_mm, Some((400.0, 300.0)));
    }

    #[test]
    fn choosing_a_profile_sets_the_boxes_and_the_limits_hold_over_them() {
        let s = Scratch::new("profile-choose");
        let cfg = s.write("m.cfg", TWO_MACHINES);
        let (_s2, mut w) = ready("profile-choose-w");
        assert!(w.load_config(&cfg));
        set(&mut w, Key::Power, "90");
        // the diode laser stops at 80 %
        assert!(!w.compute());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("max_power_percent")),
            "{:?}",
            w.status
        );
        // the CO2 laser leaves out the travel and the speed: the machine section decides, never the diode before it
        assert!(w.apply_profile(" CO2 "));
        assert_eq!(
            w.status,
            Status::ProfileApplied {
                name: "co2".to_string(),
                s_max: 100,
                max_power: 90.0,
                max_speed: 30_000.0,
            }
        );
        assert_eq!(text_of(&w, Key::SMax), "100");
        assert_eq!(text_of(&w, Key::MaxPower), "90");
        assert_eq!(text_of(&w, Key::MaxSpeed), "30000");
        assert_eq!(w.settings.machine.bed_mm, Some((100.0, 100.0)));
        assert!(w.compute());
        // and back: the limits of the diode hold again
        assert!(w.apply_profile("diode"));
        assert_eq!(text_of(&w, Key::MaxPower), "80");
        assert!(!w.compute());
        set(&mut w, Key::Power, "70");
        assert!(w.compute());
    }

    #[test]
    fn a_profile_that_is_not_in_the_file_changes_nothing_and_says_which_there_are() {
        let s = Scratch::new("profile-none");
        let cfg = s.write("m.cfg", TWO_MACHINES);
        let mut w = Window::new(Lang::En);
        assert!(w.load_config(&cfg));
        let before = (
            text_of(&w, Key::SMax),
            text_of(&w, Key::MaxPower),
            w.settings.profile.clone(),
        );
        assert!(!w.apply_profile("plasma"));
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("plasma") && e.contains("diode") && e.contains("co2")),
            "{:?}",
            w.status
        );
        assert_eq!(
            before,
            (
                text_of(&w, Key::SMax),
                text_of(&w, Key::MaxPower),
                w.settings.profile.clone()
            )
        );
        // a window with no file has no profile to choose
        let mut bare = Window::new(Lang::En);
        assert!(!bare.apply_profile("diode"));
        assert!(bare.status.is_problem());
    }

    #[test]
    fn choosing_a_profile_makes_the_work_stale_and_takes_the_confirmation_back() {
        let s = Scratch::new("profile-stale");
        let cfg = s.write("m.cfg", TWO_MACHINES);
        let (_s2, mut w) = ready("profile-stale-w");
        assert!(w.load_config(&cfg));
        assert!(w.compute());
        w.pilot_confirmed = true;
        assert!(w.apply_profile("co2"));
        assert!(w.stale);
        assert!(!w.pilot_confirmed);
    }

    #[test]
    fn the_words_of_the_machine_profile_speak_every_language() {
        let done = Status::ProfileApplied {
            name: "diode".to_string(),
            s_max: 1000,
            max_power: 80.0,
            max_speed: 6000.0,
        };
        assert_eq!(
            done.text(Lang::En),
            "Machine profile diode: S 1000, power up to 80 %, speed up to 6000 mm/min"
        );
        for l in Lang::ALL {
            let text = done.text(l);
            assert!(text.contains("diode") && text.contains("1000") && text.contains("6000"));
            assert!(!Msg::SectionMachine.tr(l).is_empty() && !Msg::NoProfile.tr(l).is_empty());
        }
    }

    const CAL_LIBRARY: &str =
        "[material m]\npower = 50\nspeed = 1000\n[material only power]\npower = 30\n";

    fn calibrating(tag: &str) -> (Scratch, Window) {
        let s = Scratch::new(tag);
        let lib = s.write("lib.cfg", CAL_LIBRARY);
        let mut w = Window::new(Lang::En);
        assert!(w.load_materials(&lib));
        w.set_mode(Mode::Calibrate);
        (s, w)
    }

    #[test]
    fn the_grid_from_a_material_is_the_ladder_of_the_command_line_with_its_figures() {
        let (_s, mut w) = calibrating("cal-material");
        // no material: the two lists, as ever
        assert!(w.cal_labels && w.cal_material.is_none());
        assert!(w.compute());
        assert!(!w.done.as_ref().unwrap().tools.contains("figures"));
        // the name is found whatever its case, and the grid is spread around the material
        assert!(w.set_cal_material(Some("M")));
        assert_eq!(w.cal_material.as_deref(), Some("m"));
        assert!(w.compute());
        let powers = [30.0, 40.0, 50.0, 60.0, 70.0];
        let feeds = [600.0, 800.0, 1000.0, 1200.0, 1400.0];
        let labels = Labels {
            height_mm: 3.0,
            power_percent: 50.0,
            feed_mm_min: 1000.0,
        };
        let expected = labelled_grid(&powers, &feeds, &Grid::default(), &labels).unwrap();
        let done = w.done.as_ref().unwrap();
        assert_eq!(done.gcode, expected);
        assert_eq!(done.summary, Summary::Calibrated { squares: 25 });
        assert!(done.tools.contains("with figures"));
        // without the figures it is the plain grid
        w.set_cal_labels(false);
        assert!(w.compute());
        let plain = grid(&powers, &feeds, &Grid::default()).unwrap();
        assert_eq!(w.done.as_ref().unwrap().gcode, plain);
        // the boxes of the ladder
        set(&mut w, Key::CalSteps, "3");
        set(&mut w, Key::CalSpread, "20");
        assert!(w.compute());
        assert_eq!(
            w.done.as_ref().unwrap().summary,
            Summary::Calibrated { squares: 9 }
        );
        // back to the lists
        assert!(w.set_cal_material(None));
        assert!(w.compute());
        assert_eq!(
            w.done.as_ref().unwrap().summary,
            Summary::Calibrated { squares: 12 }
        );
    }

    #[test]
    fn a_material_that_is_not_in_the_library_or_has_no_speed_is_refused() {
        let (_s, mut w) = calibrating("cal-refused");
        assert!(w.set_cal_material(Some("m")));
        assert!(!w.set_cal_material(Some("nothing")));
        assert!(w.status.is_problem());
        assert_eq!(w.cal_material.as_deref(), Some("m"));
        assert!(w.set_cal_material(Some("only power")));
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("has no speed")));
        // a window with no library has no material to choose
        let mut bare = Window::new(Lang::En);
        assert!(!bare.set_cal_material(Some("m")));
        assert!(bare.set_cal_material(None));
    }

    #[test]
    fn the_ladder_of_a_material_in_the_window_is_held_below_its_own_ceiling() {
        let s = Scratch::new("cal-ceiling");
        let lib = s.write(
            "lib.cfg",
            "[material capped]\npower = 50\nspeed = 1000\nmax_power = 55\nmax_speed = 1100\n",
        );
        let mut w = Window::new(Lang::En);
        assert!(w.load_materials(&lib));
        w.set_mode(Mode::Calibrate);
        assert!(w.set_cal_material(Some("capped")));
        assert!(w.compute());
        let labels = Labels {
            height_mm: 3.0,
            power_percent: 50.0,
            feed_mm_min: 1000.0,
        };
        let expected = labelled_grid(
            &[30.0, 40.0, 50.0, 55.0],
            &[600.0, 800.0, 1000.0, 1100.0],
            &Grid::default(),
            &labels,
        )
        .unwrap();
        assert_eq!(w.done.as_ref().unwrap().gcode, expected);
    }

    #[test]
    fn the_ladder_of_the_window_obeys_the_limits_and_the_boxes_say_which_is_wrong() {
        let (_s, mut w) = calibrating("cal-limits");
        assert!(w.set_cal_material(Some("m")));
        // held at the limit, never over it
        set(&mut w, Key::MaxPower, "55");
        set(&mut w, Key::MaxSpeed, "1100");
        assert!(w.compute());
        let labels = Labels {
            height_mm: 3.0,
            power_percent: 50.0,
            feed_mm_min: 1000.0,
        };
        let expected = labelled_grid(
            &[30.0, 40.0, 50.0, 55.0],
            &[600.0, 800.0, 1000.0, 1100.0],
            &Grid::default(),
            &labels,
        )
        .unwrap();
        assert_eq!(w.done.as_ref().unwrap().gcode, expected);
        // a material over the limit is refused, never lowered
        set(&mut w, Key::MaxPower, "40");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("the power of the material")));
        set(&mut w, Key::MaxPower, "100");
        set(&mut w, Key::MaxSpeed, "30000");
        // the lowest values hold the ladder up
        set(&mut w, Key::CalSpread, "90");
        set(&mut w, Key::CalMinPower, "20");
        set(&mut w, Key::CalMinFeed, "300");
        assert!(w.compute());
        let powers = ladder(50.0, 5, 90.0, 1, 20.0, 100.0).unwrap();
        let feeds = ladder(1000.0, 5, 90.0, 0, 300.0, 30000.0).unwrap();
        assert_eq!((powers[0], feeds[0]), (20.0, 300.0));
        let labels = Labels {
            height_mm: 3.0,
            power_percent: 50.0,
            feed_mm_min: 1000.0,
        };
        let expected = labelled_grid(&powers, &feeds, &Grid::default(), &labels).unwrap();
        assert_eq!(w.done.as_ref().unwrap().gcode, expected);
        // a box that is not valid says which
        set(&mut w, Key::CalSteps, "13");
        assert!(!w.compute());
        assert_eq!(w.status, Status::BadValue(Msg::CalSteps));
        set(&mut w, Key::CalSteps, "x");
        assert!(!w.compute());
        assert_eq!(w.status, Status::BadValue(Msg::CalSteps));
        set(&mut w, Key::CalSteps, "5");
        set(&mut w, Key::CalSpread, "91");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("spread_percent")));
        set(&mut w, Key::CalSpread, "40");
        set(&mut w, Key::CalMinPower, "0");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("min_power_percent")));
        set(&mut w, Key::CalMinPower, "1");
        set(&mut w, Key::CalLabelMm, "30");
        assert!(!w.compute());
        assert!(matches!(&w.status, Status::Failed(e) if e.contains("label_mm")));
    }

    #[test]
    fn a_file_of_settings_fills_the_boxes_of_the_grid_and_of_the_check() {
        let s = Scratch::new("cal-config");
        let cfg = s.write(
            "c.cfg",
            "[calibrate]\nsteps = 3\nspread_percent = 25\nlabels = off\nlabel_mm = 4\nmin_power_percent = 5\nmin_feed_mm_min = 100\n[verify]\noverscan_mm = 2.5\n",
        );
        let mut w = Window::new(Lang::En);
        assert!(w.load_config(&cfg));
        assert!(!w.cal_labels);
        for (key, text) in [
            (Key::CalSteps, "3"),
            (Key::CalSpread, "25"),
            (Key::CalLabelMm, "4"),
            (Key::CalMinPower, "5"),
            (Key::CalMinFeed, "100"),
            (Key::VerifyOverscan, "2.5"),
        ] {
            assert_eq!(text_of(&w, key), text);
        }
        // the defaults of the boxes are the defaults of the settings
        let d = Window::new(Lang::En);
        let c = CalibrateSettings::default();
        assert_eq!(text_of(&d, Key::CalSteps), c.steps.to_string());
        assert_eq!(text_of(&d, Key::CalSpread), format!("{}", c.spread_percent));
        assert_eq!(text_of(&d, Key::CalLabelMm), format!("{}", c.label_mm));
        assert_eq!(
            text_of(&d, Key::CalMinPower),
            format!("{}", c.min_power_percent)
        );
        assert_eq!(
            text_of(&d, Key::CalMinFeed),
            format!("{}", c.min_feed_mm_min)
        );
        assert_eq!(d.cal_labels, c.labels);
        assert_eq!(
            text_of(&d, Key::VerifyOverscan),
            format!("{}", crate::verify::Limits::default().overscan_mm)
        );
    }

    #[test]
    fn the_program_that_is_open_is_checked_with_the_overscan_of_its_box() {
        let s = Scratch::new("check-overscan");
        let cfg = s.write("c.cfg", "[machine]\nbed_x_mm = 10\nbed_y_mm = 10\n");
        let p = s.write(
            "o.nc",
            "G21\nG90\nF1000\nG0 X-2 Y5\nM3 S0\nG1 X0 Y5\nG1 X10 Y5 S300\nG1 X12 Y5 S0\nM5\nM2\n",
        );
        let mut w = Window::new(Lang::En);
        assert!(w.load_config(&cfg));
        assert!(w.check_lines().is_empty());
        assert!(w.open_gcode(&p));
        // nothing is allowed past the bed by default
        let lines = w.check_lines();
        assert_eq!(lines[0], "Check: it fails");
        assert!(
            lines.iter().any(|l| l.contains("outside of the bed")),
            "{lines:?}"
        );
        assert!(!w.check.as_ref().unwrap().passes());
        // the box allows what the other program does
        set(&mut w, Key::VerifyOverscan, "2");
        assert!(w.compute());
        let lines = w.check_lines();
        assert_eq!(lines.len(), 1, "{lines:?}");
        let sha = w.check.as_ref().unwrap().sha256.clone();
        assert_eq!(sha.len(), 64);
        assert_eq!(
            lines[0],
            format!("Check: it passes (SHA-256 {}...)", &sha[..12])
        );
        // the other languages say it too
        for l in Lang::ALL {
            w.lang = l;
            let line = w.check_lines().remove(0);
            assert!(line.contains(&sha[..12]), "{line}");
        }
        w.lang = Lang::En;
        // a value that is not allowed is refused and says which
        for bad in ["-1", "100.5", "x", ""] {
            set(&mut w, Key::VerifyOverscan, bad);
            assert!(!w.compute(), "{bad}");
            assert_eq!(w.status, Status::BadValue(Msg::VerifyOverscan));
        }
        // what is not a program that was opened has no check
        set(&mut w, Key::VerifyOverscan, "0");
        w.set_mode(Mode::Calibrate);
        assert!(w.compute());
        assert!(w.check.is_none() && w.check_lines().is_empty());
    }

    #[test]
    fn a_program_that_was_opened_is_sent_as_it_is_only_after_it_passes_the_check_and_the_person_ticks_the_box(
    ) {
        let sim = server::sim::LaserSim::new("op", "adm");
        let s = Scratch::new("server-opened");
        let good = "G21\nG90\nM4 S0\nG1 X5 S100 F500\nM5\nM2\n";
        let nc = s.write("a.nc", good);
        let mut w = Window::new(Lang::En);
        assert!(w.open_gcode(&nc));
        assert!(w.check.as_ref().is_some_and(|v| v.passes()));
        // it passes, but the person has not said that it is sent as it is
        assert!(!w.send_with(sim_follower(&sim)));
        assert_eq!(w.status, Status::ServerOpenedRefused);
        assert!(w.status.is_problem());
        assert!(sim.seen().is_empty());
        for l in Lang::ALL {
            assert!(Status::ServerOpenedRefused.text(l).len() > 20);
        }
        // with the box ticked it goes, byte for byte, under its own name
        w.send_opened_confirmed = true;
        assert!(w.send_with(sim_follower(&sim)));
        assert_eq!(w.status, Status::ServerSent("a.nc".to_string()));
        wait_for(&w, |w| !w.server_active());
        let bodies = sim.bodies();
        let made = bodies
            .iter()
            .find(|b| b.contains("\"kind\":\"gcode\""))
            .unwrap();
        let sent = eh3d_serverclient::Json::parse(made).unwrap();
        let text = sent
            .get("request")
            .and_then(|r| r.get("text"))
            .and_then(eh3d_serverclient::Json::as_str)
            .unwrap();
        assert_eq!(text, good, "nothing is added to a program that was opened");
        assert_eq!(
            sent.get("name").and_then(eh3d_serverclient::Json::as_str),
            Some("a.nc")
        );
        // the bytes that are open are not the bytes that were checked: refused
        w.server_forget();
        w.program
            .as_mut()
            .unwrap()
            .text
            .push_str("G1 X6 S100 F500\n");
        assert!(!w.send_with(sim_follower(&sim)));
        assert_eq!(w.status, Status::ServerOpenedRefused);
        // a program that fails the check is not sent whatever the box says
        let bad = s.write("b.nc", "G21\nG90\nM4 S0\nG1 X5 S5000 F500\nM5\nM2\n");
        assert!(w.open_gcode(&bad));
        assert!(!w.send_opened_confirmed, "a new program asks again");
        w.send_opened_confirmed = true;
        assert!(w.check.as_ref().is_some_and(|v| !v.passes()));
        assert!(!w.send_with(sim_follower(&sim)));
        assert_eq!(w.status, Status::ServerOpenedRefused);
        assert_eq!(
            sim.seen()
                .iter()
                .filter(|r| r.as_str() == "POST /api/v1/work/jobs")
                .count(),
            1,
            "only the first program reached the server"
        );
        // the limit of power of the window is the one of the check: a program over it is not sent either
        let over = s.write("c.nc", good);
        let mut limited = Window::new(Lang::En);
        set(&mut limited, Key::MaxPower, "5");
        assert!(limited.open_gcode(&over));
        limited.send_opened_confirmed = true;
        assert!(!limited.send_with(sim_follower(&sim)));
        assert_eq!(limited.status, Status::ServerOpenedRefused);
    }

    #[test]
    fn the_size_of_the_marks_is_taken_from_the_work_that_is_open() {
        let (_s, mut w) = ready("marks-from-job");
        set(&mut w, Key::WidthMm, "20");
        set(&mut w, Key::MarksWidth, "1");
        set(&mut w, Key::MarksHeight, "1");
        assert!(w.marks_from_job());
        let (width, height) = match w.status {
            Status::MarksTaken(a, b) => (a, b),
            ref other => panic!("{other:?}"),
        };
        assert_eq!(text_of(&w, Key::MarksWidth), format!("{width}"));
        assert_eq!(text_of(&w, Key::MarksHeight), format!("{height}"));
        // the dark half of the picture of 8 x 4 dots, engraved 20 mm wide, is about 10 mm wide and 10 mm high; the marks go round what burns, to a hundredth of a millimetre
        assert!((7.0..=10.2).contains(&width), "{width}");
        assert!((7.0..=10.2).contains(&height), "{height}");
        assert!(
            ((width * 100.0).round() - width * 100.0).abs() < 1e-6,
            "{width}"
        );
        assert!(w.status.text(Lang::Es).contains("Marcas"));
        for l in Lang::ALL {
            assert!(!Msg::MarksFromJob.tr(l).is_empty());
            assert!(w.status.text(l).contains(&format!("{width}")));
        }
        // the marks are then worked out from those boxes
        set(&mut w, Key::MarksArm, "2");
        w.set_mode(Mode::Marks);
        w.settings.machine.bed_mm = None;
        assert!(w.compute(), "{:?}", w.status);
        // nothing open: told, and the boxes stay
        let mut empty = Window::new(Lang::En);
        set(&mut empty, Key::MarksWidth, "33");
        assert!(!empty.marks_from_job());
        assert_eq!(empty.status, Status::NeedImage);
        assert_eq!(text_of(&empty, Key::MarksWidth), "33");
    }

    #[test]
    fn every_value_of_a_material_has_a_label_in_the_eight_languages() {
        // the editor of materials names each box with its own word and keeps the key of the file beside it
        let labels = crate::lang::material_labels();
        assert_eq!(labels.len(), materials::KEYS.len());
        for (key, msg) in materials::KEYS.iter().zip(labels) {
            let mut seen: Vec<&str> = Lang::ALL.iter().map(|l| msg.tr(*l)).collect();
            assert!(seen.iter().all(|t| !t.trim().is_empty()), "{key}");
            seen.sort_unstable();
            seen.dedup();
            assert!(seen.len() >= 4, "{key}: the languages differ: {seen:?}");
        }
    }

    #[test]
    fn a_login_of_the_panel_is_the_token_of_the_job_when_the_settings_give_none() {
        let mut w = Window::new(Lang::En);
        w.set_mode(Mode::Text);
        w.set_words("A".to_string());
        w.settings.server.server_address = "10.0.0.2:18200".to_string();
        w.settings.server.server_machine = "laser-1".to_string();
        if std::env::var(server::TOKEN_ENV).is_ok() {
            return;
        }
        // no token and no login: told what to do, with the panel among the ways
        assert!(!w.send_to_server());
        assert!(
            matches!(&w.status, Status::Failed(e) if e.contains("server_token") && e.contains("log in")),
            "{:?}",
            w.status
        );
        // with a login in the store the job has a token to send (the address is not reached here: the follower fails on its own)
        eh3d_serverclient::TokenStore::save(
            &w.login,
            "http://10.0.0.2:18200",
            &eh3d_serverclient::Secret::new("login-token"),
        )
        .unwrap();
        assert!(w.login.is_logged());
        let client = server::Client::from_settings(&w.settings.server, Lang::En)
            .unwrap()
            .with_login(w.login.clone());
        assert!(client.has_token() && client.has_login());
    }
}
