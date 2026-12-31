// =============================================================================
// EH3D-PHOENIX-LASER - src/objects.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - the settings of one object of a drawing.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! Every shape a reader gives has the identity of the object of the file it came from (`Shape::id`: the `id` of an SVG element, the handle of a DXF entity, the place of a shape of a
//! project), the same one every time the same file is read. A job may change what is done with one object: its power, its speed, its passes, its mode and the layer it belongs to
//! (`[object ID]` in a file of objects, `--object ID=power:20,passes:2` on the command line). An override can only make the object safer than its layer: the power cannot go over the
//! power of the layer, the speed cannot go under the speed of the layer, and nothing goes over the limits of the machine. A value over what the layer allows is an error with a stable
//! code (`on_excess = reject`, the default) or is brought back to the limit with a note that has the same code (`on_excess = clamp`). The program that results is checked by
//! `cut::verify_gcode` and by the gate like any other: an override is only a way to ask for other numbers, never a way around the checks.

use std::collections::HashSet;
use std::path::Path;

use crate::vconfig::{LayerMode, LayerParams, Settings};
use crate::vector::{is_valid_id, Drawing};

/// The most overrides a job holds, whatever its file says.
pub const MAX_OVERRIDES: usize = 1_000;
/// The largest file of objects that is read.
pub const MAX_FILE_BYTES: u64 = 256 * 1024;
/// The longest line of a file of objects.
pub const MAX_LINE_CHARS: usize = 512;
/// The most lines of a file of objects.
pub const MAX_LINES: usize = 20_000;
/// The longest name of the layer an object is moved to.
pub const MAX_LAYER_CHARS: usize = 64;
/// The most passes an override may ask for, whatever the machine says.
pub const MAX_PASSES: u32 = 1_000;

/// The file is larger than [`MAX_FILE_BYTES`].
pub const CODE_TOO_LARGE: &str = "PHOENIX-LASER-OBJ-TOO-LARGE";
/// A line or a section of the file is not written as it should be.
pub const CODE_SYNTAX: &str = "PHOENIX-LASER-OBJ-SYNTAX";
/// The identity of an object is not one (empty, too long, or with a character that is not a letter, a figure, `_`, `-`, `.` or `~`).
pub const CODE_BAD_ID: &str = "PHOENIX-LASER-OBJ-BAD-ID";
/// A key that an override does not have, or one given twice.
pub const CODE_BAD_KEY: &str = "PHOENIX-LASER-OBJ-BAD-KEY";
/// A value that is not a number, a mode or a name, or is out of its range.
pub const CODE_BAD_VALUE: &str = "PHOENIX-LASER-OBJ-BAD-VALUE";
/// The same object is described twice.
pub const CODE_DUPLICATE: &str = "PHOENIX-LASER-OBJ-DUPLICATE";
/// More overrides than the job allows.
pub const CODE_TOO_MANY: &str = "PHOENIX-LASER-OBJ-TOO-MANY";
/// An object that says nothing (no key).
pub const CODE_EMPTY: &str = "PHOENIX-LASER-OBJ-EMPTY";
/// An override names an object the drawing does not have.
pub const CODE_UNKNOWN_ID: &str = "PHOENIX-LASER-OBJ-UNKNOWN-ID";
/// An override moves an object to a layer the job does not have.
pub const CODE_UNKNOWN_LAYER: &str = "PHOENIX-LASER-OBJ-UNKNOWN-LAYER";
/// The power asked for is over the power of the layer of the object.
pub const CODE_POWER_ABOVE_LAYER: &str = "PHOENIX-LASER-OBJ-POWER-ABOVE-LAYER";
/// The speed asked for is under the speed of the layer of the object.
pub const CODE_SPEED_BELOW_LAYER: &str = "PHOENIX-LASER-OBJ-SPEED-BELOW-LAYER";
/// The speed asked for is over the speed limit of the machine.
pub const CODE_SPEED_OVER_LIMIT: &str = "PHOENIX-LASER-OBJ-SPEED-OVER-LIMIT";
/// The passes asked for are more than the machine allows.
pub const CODE_PASSES_OVER_LIMIT: &str = "PHOENIX-LASER-OBJ-PASSES-OVER-LIMIT";
/// The settings that result for the object are not valid or are over a limit of the machine (this one is never brought back to the limit).
pub const CODE_OVER_LIMIT: &str = "PHOENIX-LASER-OBJ-OVER-LIMIT";

/// Every code of this module, in a fixed order (what the contract lists).
pub const CODES: [&str; 15] = [
    CODE_TOO_LARGE,
    CODE_SYNTAX,
    CODE_BAD_ID,
    CODE_BAD_KEY,
    CODE_BAD_VALUE,
    CODE_DUPLICATE,
    CODE_TOO_MANY,
    CODE_EMPTY,
    CODE_UNKNOWN_ID,
    CODE_UNKNOWN_LAYER,
    CODE_POWER_ABOVE_LAYER,
    CODE_SPEED_BELOW_LAYER,
    CODE_SPEED_OVER_LIMIT,
    CODE_PASSES_OVER_LIMIT,
    CODE_OVER_LIMIT,
];

/// What is done with a value that is over what the layer allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OnExcess {
    /// An error with the code of the rule (the default).
    #[default]
    Reject,
    /// The value is brought back to the limit, with a note that has the code of the rule.
    Clamp,
}

impl OnExcess {
    pub fn from_word(word: &str) -> Option<OnExcess> {
        match word.trim().to_ascii_lowercase().as_str() {
            "reject" => Some(OnExcess::Reject),
            "clamp" => Some(OnExcess::Clamp),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            OnExcess::Reject => "reject",
            OnExcess::Clamp => "clamp",
        }
    }
}

/// What a job changes for one object. A key that is `None` leaves what the layer says.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ObjectOverride {
    /// The identity of the object (`Shape::id`).
    pub id: String,
    pub power_percent: Option<f64>,
    pub speed_mm_min: Option<f64>,
    pub passes: Option<u32>,
    pub mode: Option<LayerMode>,
    /// The layer (in lower case) the object is worked with, instead of its own.
    pub layer: Option<String>,
}

impl ObjectOverride {
    /// Whether it changes something the settings of the layer say (everything but the layer itself).
    pub fn changes_params(&self) -> bool {
        self.power_percent.is_some()
            || self.speed_mm_min.is_some()
            || self.passes.is_some()
            || self.mode.is_some()
    }

    fn is_empty(&self) -> bool {
        !self.changes_params() && self.layer.is_none()
    }
}

/// The overrides of a job and how an excess is dealt with.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectSettings {
    pub overrides: Vec<ObjectOverride>,
    pub on_excess: OnExcess,
    /// The most overrides this job holds (at most [`MAX_OVERRIDES`]; a file can only lower it).
    pub max_overrides: usize,
    /// The lines of a project with a key this version does not know, to be written back into a project.
    pub kept: Vec<KeptLine>,
}

/// A line of a file of objects with a key that is not known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptLine {
    /// The object of the line; `None` for the section `[objects]`.
    pub object: Option<String>,
    /// The line as `key = value`.
    pub text: String,
}

impl Default for ObjectSettings {
    fn default() -> Self {
        ObjectSettings {
            overrides: Vec::new(),
            on_excess: OnExcess::Reject,
            max_overrides: MAX_OVERRIDES,
            kept: Vec::new(),
        }
    }
}

fn err(code: &str, text: impl std::fmt::Display) -> String {
    format!("{code}: {text}")
}

impl ObjectSettings {
    /// Adds an override. The same object twice, more overrides than the job allows and an override that says nothing are errors.
    pub fn add(&mut self, ov: ObjectOverride) -> Result<(), String> {
        check_id(&ov.id)?;
        if self.overrides.iter().any(|o| o.id == ov.id) {
            return Err(err(
                CODE_DUPLICATE,
                format!("the object '{}' is described twice", ov.id),
            ));
        }
        if self.overrides.len() >= self.max_overrides.min(MAX_OVERRIDES) {
            return Err(err(
                CODE_TOO_MANY,
                format!(
                    "more than {} overrides",
                    self.max_overrides.min(MAX_OVERRIDES)
                ),
            ));
        }
        if ov.is_empty() {
            return Err(err(
                CODE_EMPTY,
                format!("the object '{}' says nothing to change", ov.id),
            ));
        }
        self.overrides.push(ov);
        Ok(())
    }
}

fn check_id(id: &str) -> Result<(), String> {
    if is_valid_id(id) {
        Ok(())
    } else {
        Err(err(
            CODE_BAD_ID,
            format!(
                "'{id}' is not the identity of an object (letters, figures, _ - . and ~, at most {} characters)",
                crate::vector::MAX_ID_CHARS + 6
            ),
        ))
    }
}

fn number(key: &str, value: &str) -> Result<f64, String> {
    value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| {
            err(
                CODE_BAD_VALUE,
                format!("{key} '{}' is not a number", value.trim()),
            )
        })
}

/// The keys of the section of one object.
const OBJECT_KEYS: [&str; 5] = ["power", "speed", "passes", "mode", "layer"];

/// Sets one key of an override (`power`, `speed`, `passes`, `mode` or `layer`); a key given twice, a value that is not valid and a number out of its range are errors.
pub fn set_key(ov: &mut ObjectOverride, key: &str, value: &str) -> Result<(), String> {
    let twice = |key: &str| err(CODE_BAD_KEY, format!("{key} is given twice"));
    match key {
        "power" => {
            if ov.power_percent.is_some() {
                return Err(twice(key));
            }
            let v = number(key, value)?;
            if !(v > 0.0 && v <= 100.0) {
                return Err(err(
                    CODE_BAD_VALUE,
                    format!("power is {v}: it must be more than 0 and at most 100"),
                ));
            }
            ov.power_percent = Some(v);
        }
        "speed" => {
            if ov.speed_mm_min.is_some() {
                return Err(twice(key));
            }
            let v = number(key, value)?;
            if !(1.0..=30_000.0).contains(&v) {
                return Err(err(
                    CODE_BAD_VALUE,
                    format!("speed is {v}: it must be from 1 to 30000"),
                ));
            }
            ov.speed_mm_min = Some(v);
        }
        "passes" => {
            if ov.passes.is_some() {
                return Err(twice(key));
            }
            let v = number(key, value)?;
            if v.fract() != 0.0 || !(1.0..=f64::from(MAX_PASSES)).contains(&v) {
                return Err(err(
                    CODE_BAD_VALUE,
                    format!("passes is {v}: it must be a whole number from 1 to {MAX_PASSES}"),
                ));
            }
            ov.passes = Some(v as u32);
        }
        "mode" => {
            if ov.mode.is_some() {
                return Err(twice(key));
            }
            ov.mode = Some(LayerMode::from_word(value).ok_or_else(|| {
                err(
                    CODE_BAD_VALUE,
                    format!("'{}' is not cut, engrave or skip", value.trim()),
                )
            })?);
        }
        "layer" => {
            if ov.layer.is_some() {
                return Err(twice(key));
            }
            let name = value.trim().to_lowercase();
            if name.is_empty()
                || name.chars().count() > MAX_LAYER_CHARS
                || name.chars().any(|c| c.is_control() || c == ',')
            {
                return Err(err(
                    CODE_BAD_VALUE,
                    format!(
                        "layer must be a name of 1 to {MAX_LAYER_CHARS} characters with no comma"
                    ),
                ));
            }
            ov.layer = Some(name);
        }
        _ => {
            return Err(err(
                CODE_BAD_KEY,
                format!("'{key}' is not power, speed, passes, mode or layer"),
            ))
        }
    }
    Ok(())
}

/// Reads one override as the command line gives it: `ID=power:20,passes:2` (the keys are the ones of the file, written `key:value` and joined with commas).
pub fn parse_spec(spec: &str) -> Result<ObjectOverride, String> {
    let (id, rest) = spec.split_once('=').ok_or_else(|| {
        err(
            CODE_SYNTAX,
            format!("'{spec}' is not written ID=key:value,key:value"),
        )
    })?;
    let id = id.trim();
    check_id(id)?;
    let mut ov = ObjectOverride {
        id: id.to_string(),
        ..ObjectOverride::default()
    };
    for item in rest.split(',') {
        let (key, value) = item.split_once(':').ok_or_else(|| {
            err(
                CODE_SYNTAX,
                format!("'{}' is not written key:value", item.trim()),
            )
        })?;
        set_key(&mut ov, key.trim().to_ascii_lowercase().as_str(), value)?;
    }
    Ok(ov)
}

/// Reads a file of objects: the section `[objects]` (`on_excess`, `max_overrides`) and one section `[object ID]` for each object (`power`, `speed`, `passes`, `mode`, `layer`). The
/// identity of an object is read as written (capitals count). Lines that start with `#` or `;` are notes.
pub fn parse(text: &str) -> Result<ObjectSettings, String> {
    parse_text(text, None)
}

/// The same for the file kept in a project, which may be written by a newer version: a key that is not known is told (one line each)
/// and held in [`ObjectSettings::kept`] instead of refusing the file.
pub fn parse_project(text: &str) -> Result<(ObjectSettings, Vec<String>), String> {
    let mut unknown = Vec::new();
    let settings = parse_text(text, Some(&mut unknown))?;
    Ok((settings, unknown))
}

fn parse_text(text: &str, mut unknown: Option<&mut Vec<String>>) -> Result<ObjectSettings, String> {
    enum Section {
        None,
        Objects,
        Object,
    }
    let mut out = ObjectSettings::default();
    let mut section = Section::None;
    let mut current: Option<ObjectOverride> = None;
    let mut max = MAX_OVERRIDES;
    let mut lines = 0usize;
    fn close(
        out: &mut ObjectSettings,
        current: &mut Option<ObjectOverride>,
        max: usize,
    ) -> Result<(), String> {
        if let Some(ov) = current.take() {
            // a section with nothing but keys that are not known changes nothing
            if ov.is_empty() && out.kept.iter().any(|k| k.object.as_ref() == Some(&ov.id)) {
                return Ok(());
            }
            let keep = out.max_overrides;
            out.max_overrides = max;
            let result = out.add(ov);
            out.max_overrides = keep;
            result?;
        }
        Ok(())
    }
    for (n, raw) in text.lines().enumerate() {
        let at = n + 1;
        lines += 1;
        if lines > MAX_LINES {
            return Err(err(CODE_TOO_LARGE, format!("more than {MAX_LINES} lines")));
        }
        if raw.chars().count() > MAX_LINE_CHARS {
            return Err(err(
                CODE_SYNTAX,
                format!("line {at}: longer than {MAX_LINE_CHARS} characters"),
            ));
        }
        let t = raw.trim();
        if t.is_empty() || t.starts_with('#') || t.starts_with(';') {
            continue;
        }
        if let Some(head) = t.strip_prefix('[') {
            let head = head
                .strip_suffix(']')
                .ok_or_else(|| {
                    err(
                        CODE_SYNTAX,
                        format!("line {at}: a section is not closed with ]"),
                    )
                })?
                .trim();
            close(&mut out, &mut current, max).map_err(|e| format!("line {at}: {e}"))?;
            let (word, rest) = head.split_once(char::is_whitespace).unwrap_or((head, ""));
            match (word.to_ascii_lowercase().as_str(), rest.trim()) {
                ("objects", "") => section = Section::Objects,
                ("object", id) if !id.is_empty() => {
                    check_id(id).map_err(|e| format!("line {at}: {e}"))?;
                    current = Some(ObjectOverride {
                        id: id.to_string(),
                        ..ObjectOverride::default()
                    });
                    section = Section::Object;
                }
                _ => {
                    return Err(err(
                        CODE_SYNTAX,
                        format!("line {at}: '[{head}]' is not a section (objects or object ID)"),
                    ))
                }
            }
            continue;
        }
        let (key, value) = t.split_once('=').ok_or_else(|| {
            err(
                CODE_SYNTAX,
                format!("line {at}: a setting is written key = value"),
            )
        })?;
        let key = key.trim().to_ascii_lowercase();
        match section {
            Section::None => {
                return Err(err(
                    CODE_SYNTAX,
                    format!("line {at}: a setting is outside of every section"),
                ))
            }
            Section::Objects => match key.as_str() {
                "on_excess" => {
                    out.on_excess = OnExcess::from_word(value).ok_or_else(|| {
                        err(
                            CODE_BAD_VALUE,
                            format!("line {at}: '{}' is not reject or clamp", value.trim()),
                        )
                    })?
                }
                "max_overrides" => {
                    let v = number(&key, value).map_err(|e| format!("line {at}: {e}"))?;
                    if v.fract() != 0.0 || !(1.0..=MAX_OVERRIDES as f64).contains(&v) {
                        return Err(err(
                            CODE_BAD_VALUE,
                            format!(
                                "line {at}: max_overrides must be a whole number from 1 to {MAX_OVERRIDES}"
                            ),
                        ));
                    }
                    max = v as usize;
                }
                _ => {
                    let why = err(
                        CODE_BAD_KEY,
                        format!("line {at}: '{key}' is not on_excess or max_overrides"),
                    );
                    let Some(list) = unknown.as_deref_mut() else {
                        return Err(why);
                    };
                    list.push(why);
                    out.kept.push(KeptLine {
                        object: None,
                        text: t.to_string(),
                    });
                }
            },
            Section::Object => {
                let ov = current
                    .as_mut()
                    .ok_or_else(|| err(CODE_SYNTAX, "no object"))?;
                match unknown.as_deref_mut() {
                    Some(list) if !OBJECT_KEYS.contains(&key.as_str()) => {
                        list.push(err(
                            CODE_BAD_KEY,
                            format!("line {at}: '{key}' is not a setting of an object"),
                        ));
                        out.kept.push(KeptLine {
                            object: Some(ov.id.clone()),
                            text: t.to_string(),
                        });
                    }
                    _ => set_key(ov, &key, value).map_err(|e| format!("line {at}: {e}"))?,
                }
            }
        }
    }
    close(&mut out, &mut current, max)?;
    out.max_overrides = max;
    if out.overrides.len() > max {
        return Err(err(
            CODE_TOO_MANY,
            format!("{} overrides: max_overrides is {max}", out.overrides.len()),
        ));
    }
    Ok(out)
}

/// Reads a file of objects from disk: a file larger than [`MAX_FILE_BYTES`] and one that is not UTF-8 text are refused with a stable code.
pub fn load(path: &Path) -> Result<ObjectSettings, String> {
    let shown = path.display();
    let meta = std::fs::metadata(path).map_err(|e| format!("{shown}: {e}"))?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(format!(
            "{shown}: {}",
            err(
                CODE_TOO_LARGE,
                format!("the file of objects is larger than {MAX_FILE_BYTES} bytes")
            )
        ));
    }
    let bytes = crate::pathlist::read_file(path).map_err(|e| format!("{shown}: {e}"))?;
    let text = crate::vector::decode_text_or_empty(&bytes).map_err(|e| format!("{shown}: {e}"))?;
    parse(text).map_err(|e| format!("{shown}: {e}"))
}

/// Adds the overrides of `more` to `base`; the `on_excess` of `more` is the one that holds and the most overrides is the lower of the two. An object described in both is an error, as
/// it is inside one file.
pub fn merge(base: &mut ObjectSettings, more: ObjectSettings) -> Result<(), String> {
    base.on_excess = more.on_excess;
    base.max_overrides = base.max_overrides.min(more.max_overrides);
    for ov in more.overrides {
        base.add(ov)?;
    }
    Ok(())
}

/// Checks the overrides that the settings hold on their own, before any drawing is read: how many there are, each identity and each value.
pub fn validate(s: &Settings) -> Result<(), String> {
    let o = &s.objects;
    if o.max_overrides == 0
        || o.max_overrides > MAX_OVERRIDES
        || o.overrides.len() > o.max_overrides
    {
        return Err(err(
            CODE_TOO_MANY,
            format!(
                "{} overrides: the most is {}",
                o.overrides.len(),
                o.max_overrides
            ),
        ));
    }
    let mut seen: HashSet<&str> = HashSet::new();
    for ov in &o.overrides {
        check_id(&ov.id)?;
        if !seen.insert(ov.id.as_str()) {
            return Err(err(
                CODE_DUPLICATE,
                format!("the object '{}' is described twice", ov.id),
            ));
        }
        let mut again = ObjectOverride {
            id: ov.id.clone(),
            ..ObjectOverride::default()
        };
        if let Some(v) = ov.power_percent {
            set_key(&mut again, "power", &v.to_string())?;
        }
        if let Some(v) = ov.speed_mm_min {
            set_key(&mut again, "speed", &v.to_string())?;
        }
        if let Some(v) = ov.passes {
            set_key(&mut again, "passes", &v.to_string())?;
        }
        if let Some(l) = &ov.layer {
            set_key(&mut again, "layer", l)?;
        }
    }
    Ok(())
}

/// What a shape is worked with once the overrides are applied.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    /// The group the shape belongs to, in lower case (its layer or colour, or the layer its object was moved to).
    pub layer: String,
    pub params: LayerParams,
    /// The identity of the object when its own settings differ from the ones of the layer (power, speed, passes or mode were overridden): its shapes are worked on their own.
    pub own: Option<String>,
}

fn excess(
    policy: OnExcess,
    notes: &mut Vec<String>,
    code: &str,
    text: String,
) -> Result<(), String> {
    match policy {
        OnExcess::Reject => Err(err(code, text)),
        OnExcess::Clamp => {
            let note = err(code, format!("{text} (brought back to the limit)"));
            if !notes.contains(&note) {
                notes.push(note);
            }
            Ok(())
        }
    }
}

/// The settings every shape of the drawing is worked with, in the order of `drawing.shapes`, and the notes of what was brought back to a limit. The power cannot be over the power of
/// the layer (or of the machine), the speed cannot be under the speed of the layer or over the limit of the machine, and the passes cannot be more than the machine allows: each of
/// them is an error with its code, or is brought back with a note when the job says `on_excess = clamp`. An override that names an object the drawing does not have, or a layer the job
/// does not have, is an error. A shape that no override reaches has what [`Settings::params_for`] says for its group, so a job with no overrides is worked as it always was.
pub fn resolve(drawing: &Drawing, s: &Settings) -> Result<(Vec<Resolved>, Vec<String>), String> {
    let o = &s.objects;
    let mut notes: Vec<String> = Vec::new();
    if !o.overrides.is_empty() {
        let ids: HashSet<&str> = drawing.shapes.iter().map(|sh| sh.id.as_str()).collect();
        for ov in &o.overrides {
            if !ids.contains(ov.id.as_str()) {
                return Err(err(
                    CODE_UNKNOWN_ID,
                    format!(
                        "the drawing has no object '{}' (the objects command lists them)",
                        ov.id
                    ),
                ));
            }
            if let Some(layer) = &ov.layer {
                let known = s.layers.iter().any(|(n, _)| n == layer)
                    || drawing
                        .shapes
                        .iter()
                        .any(|sh| drawing.key_of(sh, s.group_by) == *layer);
                if !known {
                    return Err(err(
                        CODE_UNKNOWN_LAYER,
                        format!(
                            "object '{}' is moved to the layer '{layer}', which the job does not have",
                            ov.id
                        ),
                    ));
                }
            }
        }
    }
    let by_id: std::collections::HashMap<&str, &ObjectOverride> =
        o.overrides.iter().map(|ov| (ov.id.as_str(), ov)).collect();
    let m = &s.machine;
    let mut out: Vec<Resolved> = Vec::with_capacity(drawing.shapes.len());
    for sh in &drawing.shapes {
        let key = drawing.key_of(sh, s.group_by);
        let ov = by_id
            .get(sh.id.as_str())
            .copied()
            .filter(|_| !sh.id.is_empty());
        let Some(ov) = ov else {
            out.push(Resolved {
                params: s.params_for(&key),
                layer: key,
                own: None,
            });
            continue;
        };
        let layer = ov.layer.clone().unwrap_or(key);
        let base = s.params_for(&layer);
        let mut p = base;
        if let Some(mode) = ov.mode {
            p.mode = mode;
        }
        if let Some(w) = ov.power_percent {
            let ceiling = base.power_percent.min(m.max_power_percent);
            if w > ceiling + 1e-9 {
                excess(
                    o.on_excess,
                    &mut notes,
                    CODE_POWER_ABOVE_LAYER,
                    format!(
                        "object '{}': power {w} % is over the {ceiling} % of its layer '{layer}'",
                        ov.id
                    ),
                )?;
                p.power_percent = ceiling;
            } else {
                p.power_percent = w;
            }
        }
        if let Some(v) = ov.speed_mm_min {
            if v > m.max_speed_mm_min + 1e-9 {
                excess(
                    o.on_excess,
                    &mut notes,
                    CODE_SPEED_OVER_LIMIT,
                    format!(
                        "object '{}': speed {v} mm/min is over the limit of {} mm/min of the machine",
                        ov.id, m.max_speed_mm_min
                    ),
                )?;
                p.speed_mm_min = m.max_speed_mm_min;
            } else if v < base.speed_mm_min - 1e-9 {
                excess(
                    o.on_excess,
                    &mut notes,
                    CODE_SPEED_BELOW_LAYER,
                    format!(
                        "object '{}': speed {v} mm/min is under the {} mm/min of its layer '{layer}'",
                        ov.id, base.speed_mm_min
                    ),
                )?;
                p.speed_mm_min = base.speed_mm_min;
            } else {
                p.speed_mm_min = v;
            }
        }
        if let Some(n) = ov.passes {
            if n > m.max_passes {
                excess(
                    o.on_excess,
                    &mut notes,
                    CODE_PASSES_OVER_LIMIT,
                    format!(
                        "object '{}': {n} passes are more than the {} the machine allows",
                        ov.id, m.max_passes
                    ),
                )?;
                p.passes = m.max_passes;
            } else {
                p.passes = n;
            }
        }
        // the checks that nothing brings back: the values must be valid and inside the limits of the machine
        if p.mode != LayerMode::Skip {
            p.validate(m.max_passes)
                .map_err(|e| err(CODE_OVER_LIMIT, format!("object '{}': {e}", ov.id)))?;
            crate::safety::check_power("power", p.power_percent, m.max_power_percent)
                .map_err(|e| err(CODE_OVER_LIMIT, format!("object '{}': {e}", ov.id)))?;
            crate::safety::check_speed("speed", p.speed_mm_min, m.max_speed_mm_min)
                .map_err(|e| err(CODE_OVER_LIMIT, format!("object '{}': {e}", ov.id)))?;
        }
        out.push(Resolved {
            own: ov.changes_params().then(|| ov.id.clone()),
            layer,
            params: p,
        });
    }
    Ok((out, notes))
}

/// Whether the job would take one override on its own: the same rules as [`resolve`] (what would be brought back to a limit comes as notes, what is refused as the error with its
/// code). Only the strokes of its object, and one of the layer it is moved to, are looked at.
pub fn check(drawing: &Drawing, s: &Settings, ov: &ObjectOverride) -> Result<Vec<String>, String> {
    let mut part = Drawing {
        source: drawing.source,
        shapes: Vec::new(),
        warnings: Vec::new(),
        page_height_mm: drawing.page_height_mm,
    };
    part.shapes
        .extend(drawing.shapes.iter().filter(|sh| sh.id == ov.id).cloned());
    if let Some(layer) = &ov.layer {
        let there = drawing
            .shapes
            .iter()
            .find(|sh| sh.id != ov.id && drawing.key_of(sh, s.group_by) == *layer);
        part.shapes.extend(there.cloned());
    }
    let mut one = s.clone();
    one.objects.overrides = vec![ov.clone()];
    resolve(&part, &one).map(|(_, notes)| notes)
}

/// The overrides written as a file of objects, which [`parse`] reads back to the same.
pub fn to_text(o: &ObjectSettings) -> String {
    let mut out = format!(
        "[objects]\non_excess = {}\nmax_overrides = {}\n",
        o.on_excess.word(),
        o.max_overrides
    );
    for ov in &o.overrides {
        out.push_str(&format!("\n[object {}]\n", ov.id));
        if let Some(v) = ov.power_percent {
            out.push_str(&format!("power = {v}\n"));
        }
        if let Some(v) = ov.speed_mm_min {
            out.push_str(&format!("speed = {v}\n"));
        }
        if let Some(v) = ov.passes {
            out.push_str(&format!("passes = {v}\n"));
        }
        if let Some(v) = ov.mode {
            out.push_str(&format!("mode = {}\n", v.word()));
        }
        if let Some(v) = &ov.layer {
            out.push_str(&format!("layer = {v}\n"));
        }
    }
    out
}

/// [`to_text`] with the lines of a project that this version does not know put back into their sections: for a project only, because
/// a file of the person with such a line is refused.
pub fn to_project_text(o: &ObjectSettings) -> String {
    let lines_of = |object: Option<&str>| -> String {
        o.kept
            .iter()
            .filter(|k| k.object.as_deref() == object)
            .map(|k| format!("{}\n", k.text))
            .collect()
    };
    let mut out = String::new();
    let mut section: Option<String> = None;
    let mut written = HashSet::new();
    let mut open = false;
    for line in to_text(o).split_inclusive('\n') {
        if let Some(head) = line.strip_prefix('[') {
            // the lines kept of a section go at its end, so none before the first header
            if open {
                out.push_str(&lines_of(section.as_deref()));
            }
            open = true;
            section = head
                .strip_prefix("object ")
                .map(|rest| rest.trim_end().trim_end_matches(']').to_string());
            written.extend(section.clone());
        }
        out.push_str(line);
    }
    out.push_str(&lines_of(section.as_deref()));
    for k in &o.kept {
        if let Some(id) = &k.object {
            if written.insert(id.clone()) {
                out.push_str(&format!("\n[object {id}]\n{}", lines_of(Some(id))));
            }
        }
    }
    out
}

/// An object of a drawing, for the `objects` command and the lists of the clients.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectInfo {
    pub id: String,
    pub name: Option<String>,
    /// The group of its first stroke (layer or colour, in lower case).
    pub layer: String,
    pub strokes: usize,
    pub closed: usize,
    pub length_mm: f64,
}

/// The objects of a drawing in the order they appear, with the group of each and how much of the drawing it is.
pub fn list(drawing: &Drawing, s: &Settings) -> Vec<ObjectInfo> {
    let mut out: Vec<ObjectInfo> = Vec::new();
    let mut at_of: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for sh in drawing.shapes.iter().filter(|sh| !sh.id.is_empty()) {
        let at = match at_of.get(sh.id.as_str()) {
            Some(&i) => i,
            None => {
                at_of.insert(sh.id.as_str(), out.len());
                out.push(ObjectInfo {
                    id: sh.id.clone(),
                    name: sh.name.clone(),
                    layer: drawing.key_of(sh, s.group_by),
                    strokes: 0,
                    closed: 0,
                    length_mm: 0.0,
                });
                out.len() - 1
            }
        };
        out[at].strokes += 1;
        out[at].closed += usize::from(sh.closed);
        out[at].length_mm += crate::vector::path_len(&sh.pts, sh.closed);
    }
    out
}
