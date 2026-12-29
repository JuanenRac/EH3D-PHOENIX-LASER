// =============================================================================
// EH3D-PHOENIX-LASER - src/eh3dfile.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - the branch `laser/` of an `.eh3d` project.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//
// One `.eh3d` file holds a branch for each program of the suite (the format is the crate `eh3d-project` of EH3D-COMMON). This program writes only `laser/`: what it takes from another
// branch is a copy with a reference that remembers the content hash and the format of its source, so that a later change of the source is told as out of date. Every other branch, known
// or not, keeps its bytes. Nothing in a project is run.

use std::collections::BTreeMap;
use std::path::Path;

use eh3d_project::appbranch::{
    self, counted, extension_of, file_name, read_bounded, BranchError, BranchKit, BranchResult,
    Conversion, Notice,
};
use eh3d_project::meta::ConversionReport;
use eh3d_project::Project;

use crate::dxf::read_dxf;
use crate::lbrn2::read_project;
use crate::svg::read_svg;
use crate::vector::{Drawing, GroupBy, ReadOptions};
use crate::{materials, vconfig};

pub use eh3d_project::appbranch::{Identity, Listing, Row, EXTENSION};

/// The branch this program owns.
pub const BRANCH: &str = "laser";
/// The format of the branch, `major.minor`.
pub const FORMAT: &str = "1.0";
/// The record of the branch that says which of its files is what.
pub const MANIFEST: &str = "laser.json";
/// A program of the laser larger than this is not put into a project.
const MAX_PROGRAM_BYTES: u64 = 256 << 20;
/// A settings file or a library of materials larger than this is not put into a project.
const MAX_SETTINGS_BYTES: u64 = 4 << 20;
const DRAWING_DIR: &str = "drawing/";
/// The secrets of the settings file: none of them goes into a project.
const SECRET_KEYS: [&str; 2] = ["server_token", "server_station_key"];

const KIT: BranchKit<'static> = BranchKit::new(BRANCH, FORMAT, MANIFEST, env!("CARGO_PKG_VERSION"));

/// What `save` is given: only what is there replaces what the branch holds.
#[derive(Debug, Default, Clone)]
pub struct Inputs {
    /// The drawing (SVG, DXF, LBRN2 or LBRN).
    pub drawing: Option<String>,
    /// The settings file.
    pub config: Option<String>,
    /// The library of materials.
    pub materials: Option<String>,
    /// The file of objects (the settings of single objects).
    pub objects: Option<String>,
    /// Programs of the laser (G-code).
    pub programs: Vec<String>,
}

/// What the branch `laser/` holds.
#[derive(Debug, Clone, Default)]
pub struct Opened {
    /// The drawing of the work, as a name inside the branch.
    pub drawing: Option<String>,
    /// How many shapes and layers the drawing has.
    pub shapes: Option<(usize, usize)>,
    /// The settings file.
    pub settings: Option<String>,
    /// The library of materials.
    pub materials: Option<String>,
    /// The file of objects.
    pub objects: Option<String>,
    /// The choices of the air boxes of the layers.
    pub air: Option<String>,
    /// The programs.
    pub programs: Vec<String>,
    /// The report of the last import.
    pub report: Option<ConversionReport>,
    /// What is out of date or wrong.
    pub warnings: Vec<String>,
    /// The files written out, when the branch was taken out.
    pub written: Option<usize>,
    /// The bytes of every file of the branch, by its name inside it.
    pub files: BTreeMap<String, Vec<u8>>,
}

/// A file on its way into the branch: the name it is told by and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// The name of the file, or the path it was read from.
    pub name: String,
    /// What it holds.
    pub bytes: Vec<u8>,
}

/// What [`save_contents`] puts into the branch: only what is there replaces what the branch holds.
#[derive(Debug, Default, Clone)]
pub struct Contents {
    /// The drawing, under the name of its file.
    pub drawing: Option<Held>,
    /// The settings file.
    pub config: Option<Held>,
    /// The library of materials.
    pub materials: Option<Held>,
    /// The file of objects.
    pub objects: Option<Held>,
    /// The choices of the air boxes of the layers, as [`air_text`] writes them.
    pub air: Option<Held>,
    /// Programs of the laser, each under the name of its file.
    pub programs: Vec<Held>,
}

impl Contents {
    /// Whether there is nothing to put.
    pub fn is_empty(&self) -> bool {
        self.drawing.is_none()
            && self.config.is_none()
            && self.materials.is_none()
            && self.objects.is_none()
            && self.air.is_none()
            && self.programs.is_empty()
    }
}

/// The choices of the air boxes as a file of the branch: the name of each layer the person chose and whether it wants the air.
pub fn air_text(choices: &BTreeMap<String, bool>) -> Vec<u8> {
    let map: serde_json::Map<String, serde_json::Value> = choices
        .iter()
        .map(|(name, on)| (name.clone(), serde_json::Value::Bool(*on)))
        .collect();
    serde_json::Value::Object(map).to_string().into_bytes()
}

/// Reads what [`air_text`] writes.
pub fn air_choices(bytes: &[u8]) -> Result<BTreeMap<String, bool>, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("not the choices of the air: {e}"))
}

fn describe(e: BranchError) -> String {
    e.to_string()
}

fn said(notices: Vec<Notice>) -> Vec<String> {
    notices.iter().map(ToString::to_string).collect()
}

/// The secret a settings file gives a value to, in a setting or left in a comment. The explanations that the program and its examples
/// write beside these keys are not secrets.
pub(crate) fn secret_of(bytes: &[u8]) -> Option<&'static str> {
    for line in String::from_utf8_lossy(bytes).split(['\n', '\r']) {
        let line = line.to_ascii_lowercase();
        for key in SECRET_KEYS {
            for (at, _) in line.match_indices(key) {
                let rest = line[at + key.len()..].trim_start();
                let Some(value) = rest.strip_prefix('=').map(str::trim) else {
                    continue;
                };
                let explained = line[..at].contains(['#', ';'])
                    && (value.starts_with('(')
                        || value.starts_with("the ")
                        || value == "a-token-of-this-program");
                if !value.is_empty() && !explained {
                    return Some(key);
                }
            }
        }
    }
    None
}

/// The text of a settings file or of a library, as its loader reads it.
pub(crate) fn text_of(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned()
}

fn parse_drawing(name: &str, bytes: &[u8], opts: &ReadOptions) -> Result<Drawing, String> {
    match extension_of(name).as_str() {
        "svg" => read_svg(bytes, opts),
        "dxf" => read_dxf(bytes, opts),
        "lbrn2" | "lbrn" => read_project(bytes, opts).map(|p| p.drawing),
        "plt" | "hpgl" => crate::hpgl::read_hpgl(bytes, opts),
        _ => Err("it is not an SVG, a DXF, an HP-GL or an LBRN2 file".to_string()),
    }
    .map_err(|e| format!("{name}: {e}"))
}

/// What kind of thing a file taken from another branch is.
fn artifact_of(name: &str) -> &'static str {
    match extension_of(name).as_str() {
        "svg" | "dxf" | "plt" | "hpgl" | "lbrn2" | "lbrn" => "outline2d",
        "stl" | "obj" | "3mf" | "step" | "stp" => "mesh3d",
        _ => "file",
    }
}

/// Whether a file may be read with the folders of `[paths] allowed` that hold (all pass when none do).
fn read_ok(path: &Path) -> Result<(), String> {
    crate::pathlist::check_read(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Whether a file or a folder may be written with the folders of `[paths] allowed` that hold.
fn write_ok(path: &Path) -> Result<(), String> {
    crate::pathlist::check_write(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// `read_bounded` after the check of the folders.
fn bounded(path: &Path, max: u64) -> Result<Vec<u8>, String> {
    read_ok(path)?;
    read_bounded(path, max).map_err(describe)
}

/// Puts the work of the laser into the branch `laser/` of the project at `path`, creating the project when it is not there. What is not given stays as it was.
pub fn save(
    path: &Path,
    inputs: &Inputs,
    identity: &Identity,
    read: &ReadOptions,
) -> Result<Vec<String>, String> {
    let mut contents = Contents::default();
    if let Some(file) = &inputs.drawing {
        let bytes = bounded(Path::new(file), read.limits.max_file_bytes as u64)?;
        let name = file_name(Path::new(file)).map_err(describe)?;
        contents.drawing = Some(Held { name, bytes });
    }
    let small = |file: &String| -> Result<Held, String> {
        let bytes = bounded(Path::new(file), MAX_SETTINGS_BYTES)?;
        Ok(Held {
            name: file.clone(),
            bytes,
        })
    };
    contents.config = inputs.config.as_ref().map(small).transpose()?;
    contents.materials = inputs.materials.as_ref().map(small).transpose()?;
    contents.objects = inputs.objects.as_ref().map(small).transpose()?;
    // the files of the person are held to every key, before anything is written
    let strict = |held: &Held, check: fn(&str) -> Result<(), String>| {
        check(&text_of(&held.bytes)).map_err(|e| format!("{}: {e}", held.name))
    };
    if let Some(held) = &contents.config {
        strict(held, |t| vconfig::parse(t).map(drop))?;
    }
    if let Some(held) = &contents.materials {
        strict(held, |t| materials::parse(t).map(drop))?;
    }
    if let Some(held) = &contents.objects {
        strict(held, |t| crate::objects::parse(t).map(drop))?;
    }
    for file in &inputs.programs {
        let bytes = bounded(Path::new(file), MAX_PROGRAM_BYTES)?;
        let name = file_name(Path::new(file)).map_err(describe)?;
        contents.programs.push(Held { name, bytes });
    }
    save_contents(path, &contents, identity, read)
}

/// The same as [`save`] with the files already read, which is how the window gives what it holds. Everything is checked before anything is written.
pub fn save_contents(
    path: &Path,
    contents: &Contents,
    identity: &Identity,
    read: &ReadOptions,
) -> Result<Vec<String>, String> {
    write_ok(path)?;
    if contents.is_empty() {
        return Err(
            "there is nothing to save: give a drawing, settings, materials or a program".into(),
        );
    }
    let drawing = match &contents.drawing {
        Some(held) => {
            parse_drawing(&held.name, &held.bytes, read)?;
            Some((format!("{DRAWING_DIR}{}", held.name), held.bytes.clone()))
        }
        None => None,
    };
    if let Some(held) = &contents.config {
        // a project is a file that is passed on: no secret of the server ever goes into it
        if let Some(key) = secret_of(&held.bytes) {
            return Err(format!(
                "{}: it holds {key}, a secret of the server, so it is not put in the project (take the line out or leave the settings out)",
                held.name
            ));
        }
        // keys of a newer version come back from a project and stay in it; `save` holds the files of the person to every key
        vconfig::parse_project(&text_of(&held.bytes)).map_err(|e| format!("{}: {e}", held.name))?;
    }
    if let Some(held) = &contents.materials {
        materials::parse_project(&text_of(&held.bytes))
            .map_err(|e| format!("{}: {e}", held.name))?;
    }
    if let Some(held) = &contents.objects {
        crate::objects::parse_project(&text_of(&held.bytes))
            .map_err(|e| format!("{}: {e}", held.name))?;
    }
    if let Some(held) = &contents.air {
        air_choices(&held.bytes).map_err(|e| format!("{}: {e}", held.name))?;
    }
    let programs: Vec<(String, Vec<u8>)> = contents
        .programs
        .iter()
        .map(|held| (format!("programs/{}", held.name), held.bytes.clone()))
        .collect();
    for (rel, _) in drawing.iter().chain(programs.iter()) {
        KIT.check_name(rel).map_err(describe)?;
    }

    let (_, notices) = KIT
        .update(path, identity, |_, copy| {
            if let Some((rel, bytes)) = drawing {
                copy.put(&rel, bytes)?;
                copy.choose("drawing", DRAWING_DIR, &rel);
            }
            if let Some(held) = &contents.config {
                copy.put("settings/laser.cfg", held.bytes.clone())?;
                copy.set("settings", "settings/laser.cfg");
            }
            if let Some(held) = &contents.materials {
                copy.put("settings/materials.cfg", held.bytes.clone())?;
                copy.set("materials", "settings/materials.cfg");
            }
            if let Some(held) = &contents.objects {
                copy.put("settings/objects.cfg", held.bytes.clone())?;
                copy.set("objects", "settings/objects.cfg");
            }
            if let Some(held) = &contents.air {
                copy.put("settings/air.json", held.bytes.clone())?;
                copy.set("air", "settings/air.json");
            }
            for (rel, bytes) in programs {
                copy.put(&rel, bytes)?;
                copy.add_to_list("programs", &rel);
            }
            Ok(())
        })
        .map_err(describe)?;
    Ok(said(notices))
}

/// The report of reading a drawing of another program: what was read, what was not and what writing it again cannot say.
fn report_of(name: &str, bytes: &[u8], read: &ReadOptions) -> Result<ConversionReport, String> {
    let ext = extension_of(name);
    let mut got = Vec::new();
    let mut not_read = Vec::new();
    let mut export_losses = Vec::new();
    let (format, drawing) = if ext == "lbrn2" || ext == "lbrn" {
        let project = read_project(bytes, read).map_err(|e| format!("{name}: {e}"))?;
        got.push(counted("layer settings", project.cut_settings.len(), None));
        if !project.pictures.is_empty() {
            not_read.push(counted(
                "pictures",
                project.pictures.len(),
                Some("a picture is not part of the vector drawing; engrave it from the original"),
            ));
        }
        for (reason, count) in &project.stats.skipped {
            not_read.push(counted("shapes", *count, Some(reason)));
        }
        for (element, count) in &project.stats.unknown_parts {
            not_read.push(counted(
                element,
                *count,
                Some("an element the reader does not know"),
            ));
        }
        export_losses.push(counted(
            "project settings",
            1,
            Some("no LightBurn project is written: convert writes SVG or DXF without power, speed, passes or pictures"),
        ));
        (ext.as_str(), project.drawing)
    } else {
        let drawing = parse_drawing(name, bytes, read)?;
        export_losses.push(counted(
            "curves and text",
            drawing.shapes.len(),
            Some("convert writes the shapes as straight pieces within the tolerance"),
        ));
        (ext.as_str(), drawing)
    };
    got.push(counted("shapes", drawing.shapes.len(), None));
    got.push(counted(
        "closed shapes",
        drawing.shapes.iter().filter(|s| s.closed).count(),
        None,
    ));
    got.push(counted("layers", drawing.keys(GroupBy::Auto).len(), None));
    got.push(counted(
        "points",
        drawing.shapes.iter().map(|s| s.pts.len()).sum(),
        None,
    ));
    let dimensions = crate::dxf::ignored_dimensions(&drawing);
    if dimensions > 0 {
        not_read.push(counted(
            "dimensions",
            dimensions,
            Some("a measurement of the drawing is never cut or engraved"),
        ));
    }
    for warning in &drawing.warnings {
        if !warning.ends_with(crate::dxf::DIMENSIONS_NOTE_TAIL) {
            not_read.push(counted("note", 1, Some(warning)));
        }
    }
    let conversion = Conversion {
        read: got,
        not_read,
        export_losses,
    };
    Ok(appbranch::conversion_report(
        "phoenix-laser",
        env!("CARGO_PKG_VERSION"),
        format,
        name,
        bytes,
        conversion,
    ))
}

/// Imports a drawing of another program: the original is kept byte for byte under `laser/origin/` with a report of the conversion, and it becomes the drawing of the work.
pub fn import(
    path: &Path,
    source: &Path,
    identity: &Identity,
    read: &ReadOptions,
) -> Result<(ConversionReport, Vec<String>), String> {
    write_ok(path)?;
    let name = file_name(source).map_err(describe)?;
    let bytes = bounded(source, read.limits.max_file_bytes as u64)?;
    let report = report_of(&name, &bytes, read)?;
    let notices = KIT
        .import(path, identity, bytes, &report, |copy, original| {
            copy.choose("drawing", DRAWING_DIR, original);
            Ok(())
        })
        .map_err(describe)?;
    Ok((report, said(notices)))
}

/// Copies a file of another branch into `laser/taken/`, with a reference that remembers the state of its source. A drawing becomes the drawing of the work.
pub fn take(
    path: &Path,
    branch: &str,
    rel: &str,
    read: &ReadOptions,
) -> Result<(String, Vec<String>), String> {
    write_ok(path)?;
    let artifact = artifact_of(rel);
    let outline = artifact == "outline2d";
    let check = |bytes: &[u8]| -> BranchResult<()> {
        if outline {
            if bytes.len() > read.limits.max_file_bytes {
                return Err(BranchError::Refused(format!(
                    "{branch}/{rel}: the drawing is too large"
                )));
            }
            parse_drawing(rel, bytes, read).map_err(BranchError::Refused)?;
        }
        Ok(())
    };
    let (target, notices) = KIT
        .take(path, branch, rel, artifact, check, |copy, target| {
            if outline {
                copy.choose("drawing", DRAWING_DIR, target);
            }
        })
        .map_err(describe)?;
    Ok((target, said(notices)))
}

/// The branches of a project, with what is out of date.
pub fn list(path: &Path) -> Result<Listing, String> {
    read_ok(path)?;
    appbranch::list(path).map_err(describe)
}

fn read_branch(path: &Path) -> Result<(Project, Opened), String> {
    read_ok(path)?;
    let (project, copy, warnings) = KIT.open(path).map_err(describe)?;
    let opened = Opened {
        drawing: copy.text("drawing"),
        settings: copy.text("settings"),
        materials: copy.text("materials"),
        objects: copy.text("objects"),
        air: copy.text("air"),
        programs: copy.list("programs"),
        warnings,
        report: copy.report().map_err(describe)?,
        files: copy.files().clone(),
        ..Opened::default()
    };
    Ok((project, opened))
}

/// What the branch `laser/` holds, with the bytes of its files and without reading the drawing.
pub fn held(path: &Path) -> Result<Opened, String> {
    read_branch(path).map(|(_, opened)| opened)
}

/// Opens the branch `laser/`: reads and checks what it holds and, with `into`, writes its files there (a file that is there is never written over).
pub fn open(path: &Path, into: Option<&Path>, read: &ReadOptions) -> Result<Opened, String> {
    let (mut project, mut opened) = read_branch(path)?;
    if let Some(dir) = into {
        write_ok(dir)?;
    }
    if let Some(rel) = &opened.drawing {
        let bytes = opened
            .files
            .get(rel)
            .ok_or_else(|| format!("{BRANCH}/{rel}: the drawing is not in the branch"))?;
        let drawing = parse_drawing(rel, bytes, read)?;
        opened.shapes = Some((drawing.shapes.len(), drawing.keys(GroupBy::Auto).len()));
    }
    if let Some(dir) = into {
        opened.written = Some(
            project
                .extract_branch(BRANCH, dir)
                .map_err(|e| e.to_string())?,
        );
    }
    Ok(opened)
}

/// Writes the files of any branch into a folder, byte for byte (a file that is there is never written over).
pub fn extract(path: &Path, branch: &str, dir: &Path) -> Result<usize, String> {
    read_ok(path)?;
    write_ok(dir)?;
    appbranch::extract(path, branch, dir).map_err(describe)
}
