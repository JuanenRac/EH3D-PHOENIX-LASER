// =============================================================================
// EH3D-PHOENIX-LASER - src/winobjects.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - the objects of the drawing in the window.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! The part of the state of the window for the objects of a drawing: their list, the settings of one object (power, speed, passes, mode and layer), what the job would refuse of them
//! and with which code, and the file of objects. The rules are the ones of `objects`: an override can only make an object safer than its layer, and the program it gives is checked like
//! any other. All of it is tested without a screen.

use std::path::Path;

use crate::objects::{self, ObjectInfo, ObjectOverride, ObjectSettings, OnExcess};
use crate::vconfig::{LayerMode, Settings};
use crate::window::{name_of, same_file, write_atomic, Status, Window};

/// One object as the window lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectRow {
    pub info: ObjectInfo,
    /// What the job changes for it.
    pub ov: Option<ObjectOverride>,
    /// Why the job would be refused because of this override (it starts with its code when the rules of the objects refuse it).
    pub refused: Option<String>,
    /// What would be brought back to a limit (only when the job says `clamp`).
    pub clamped: Vec<String>,
}

/// What the window keeps for the list of the objects and the boxes of the one that is selected.
#[derive(Debug, Clone, Default)]
pub struct ObjectsPane {
    pub selected: Option<String>,
    pub power: String,
    pub speed: String,
    pub passes: String,
    pub mode: Option<LayerMode>,
    pub layer: String,
    /// The list as it was worked out; `None` after a change.
    pub(crate) rows: Option<Vec<ObjectRow>>,
}

impl Window {
    /// The objects of the drawing that is open, with what the job changes of each and what it would refuse. An override that names an object the drawing does not have is listed too
    /// (with no strokes), so that it can be seen and removed.
    pub fn object_rows(&mut self) -> &[ObjectRow] {
        if self.objects_pane.rows.is_none() {
            let rows = self.work_out_object_rows();
            self.objects_pane.rows = Some(rows);
        }
        self.objects_pane.rows.as_deref().unwrap_or_default()
    }

    fn work_out_object_rows(&self) -> Vec<ObjectRow> {
        let Some(file) = &self.vector else {
            return Vec::new();
        };
        let (settings, broken) = match self.layer_settings() {
            Ok(s) => (s, None),
            Err(status) => (self.settings.clone(), Some(status.text(self.lang))),
        };
        let overrides = &self.settings.objects.overrides;
        let check = |ov: &ObjectOverride| -> (Option<String>, Vec<String>) {
            if let Some(why) = &broken {
                return (Some(why.clone()), Vec::new());
            }
            match objects::check(&file.drawing, &settings, ov) {
                Err(e) => (Some(e), Vec::new()),
                Ok(clamped) => (self.material_ceiling_of(ov).err(), clamped),
            }
        };
        let row = |info: ObjectInfo, ov: Option<&ObjectOverride>| {
            let (refused, clamped) = ov.map_or((None, Vec::new()), check);
            ObjectRow {
                info,
                ov: ov.cloned(),
                refused,
                clamped,
            }
        };
        let by_id: std::collections::HashMap<&str, &ObjectOverride> =
            overrides.iter().map(|o| (o.id.as_str(), o)).collect();
        let listed = objects::list(&file.drawing, &settings);
        let known: std::collections::HashSet<String> =
            listed.iter().map(|o| o.id.clone()).collect();
        let mut rows: Vec<ObjectRow> = overrides
            .iter()
            .filter(|o| !known.contains(&o.id))
            .map(|o| {
                let gone = ObjectInfo {
                    id: o.id.clone(),
                    name: None,
                    layer: String::new(),
                    strokes: 0,
                    closed: 0,
                    length_mm: 0.0,
                };
                row(gone, Some(o))
            })
            .collect();
        rows.extend(listed.into_iter().map(|info| {
            let ov = by_id.get(info.id.as_str()).copied();
            row(info, ov)
        }));
        rows
    }

    /// The ceiling of the chosen material holds over what an override asks for, as on the command line.
    pub(crate) fn material_ceiling_of(&self, ov: &ObjectOverride) -> Result<(), String> {
        let material = self
            .material
            .as_deref()
            .and_then(|name| self.materials.as_ref()?.find(name));
        match material {
            Some(m) => m
                .check_limits(ov.power_percent, ov.speed_mm_min)
                .map_err(|e| format!("object {}: {e}", ov.id)),
            None => Ok(()),
        }
    }

    /// Selects an object and fills the boxes with what the job changes of it.
    pub fn select_object(&mut self, id: &str) {
        let ov = self
            .settings
            .objects
            .overrides
            .iter()
            .find(|o| o.id == id)
            .cloned()
            .unwrap_or_default();
        let pane = &mut self.objects_pane;
        let text = |v: Option<f64>| v.map(|v| v.to_string()).unwrap_or_default();
        pane.selected = Some(id.to_string());
        pane.power = text(ov.power_percent);
        pane.speed = text(ov.speed_mm_min);
        pane.passes = ov.passes.map(|v| v.to_string()).unwrap_or_default();
        pane.mode = ov.mode;
        pane.layer = ov.layer.unwrap_or_default();
    }

    /// Makes the boxes the override of the selected object; boxes that are all empty remove it. A value that is not valid changes nothing and says its code.
    pub fn apply_object_boxes(&mut self) -> bool {
        let Some(id) = self.objects_pane.selected.clone() else {
            return false;
        };
        let pane = &self.objects_pane;
        let mut ov = ObjectOverride {
            id: id.clone(),
            mode: pane.mode,
            ..ObjectOverride::default()
        };
        for (key, value) in [
            ("power", &pane.power),
            ("speed", &pane.speed),
            ("passes", &pane.passes),
            ("layer", &pane.layer),
        ] {
            if !value.trim().is_empty() {
                if let Err(e) = objects::set_key(&mut ov, key, value) {
                    self.status = Status::Failed(e);
                    return false;
                }
            }
        }
        if !ov.changes_params() && ov.layer.is_none() {
            self.remove_object_override(&id);
            return true;
        }
        let list = &mut self.settings.objects.overrides;
        match list.iter().position(|o| o.id == id) {
            Some(at) => list[at] = ov,
            None => {
                if let Err(e) = self.settings.objects.add(ov) {
                    self.status = Status::Failed(e);
                    return false;
                }
            }
        }
        self.mark_stale();
        true
    }

    pub fn remove_object_override(&mut self, id: &str) {
        let list = &mut self.settings.objects.overrides;
        let before = list.len();
        list.retain(|o| o.id != id);
        if list.len() != before {
            self.mark_stale();
        }
        if self.objects_pane.selected.as_deref() == Some(id) {
            self.select_object(id);
        }
    }

    /// What is done with a value over what the layer allows (`reject` unless the person says otherwise).
    pub fn set_object_excess(&mut self, policy: OnExcess) {
        if self.settings.objects.on_excess != policy {
            self.settings.objects.on_excess = policy;
            self.mark_stale();
        }
    }

    /// Makes these the overrides of the work.
    pub(crate) fn show_objects(&mut self, objects: ObjectSettings) {
        self.settings.objects = objects;
        self.objects_pane = ObjectsPane::default();
        self.mark_stale();
    }

    /// Reads a file of objects; it replaces the overrides of the window. A file that is refused changes nothing.
    pub fn load_objects(&mut self, path: &Path) -> bool {
        let loaded = crate::pathlist::check_read(path)
            .map_err(|e| format!("{}: {e}", path.display()))
            .and_then(|()| objects::load(path));
        match loaded {
            Ok(found) => {
                self.show_objects(found);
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

    /// Writes the overrides as a file of objects, never over a file the work is made from.
    pub fn save_objects(&mut self, path: &Path) -> bool {
        let inputs = [
            self.vector.as_ref().map(|v| &v.path),
            self.config_path.as_ref(),
            self.materials_path.as_ref(),
            self.suite.file.as_ref(),
        ];
        if inputs.into_iter().flatten().any(|p| same_file(p, path)) || self.keeps_in(path) {
            self.status = Status::SameFile(path.display().to_string());
            return false;
        }
        if let Some(why) = self.outside.refuse_write(path, self.lang) {
            self.status = Status::Failed(why);
            return false;
        }
        match write_atomic(path, &objects::to_text(&self.settings.objects)) {
            Ok(()) => {
                self.outside.remember(path);
                self.status = Status::Written(name_of(path));
                true
            }
            Err(e) => {
                self.status = Status::Failed(e);
                false
            }
        }
    }

    /// The settings of a job with these overrides left out (for work that is not made from the objects of the drawing).
    pub(crate) fn settings_without_objects(&self) -> Settings {
        let mut s = self.settings.clone();
        s.objects = ObjectSettings::default();
        s
    }
}
