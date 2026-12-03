// EH3D-PHOENIX-LASER - the objects of a drawing.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! Every shape a reader gives has the identity of the object of the file it came from (`Shape::id`: the `id` of an SVG element, the handle of a DXF entity, the place of a shape of a
//! project), the same one every time the same file is read, and a name a person can read when the file gives one. This module lists the objects of a drawing.

use crate::vconfig::Settings;
use crate::vector::Drawing;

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

/// The objects of a drawing in the order they appear, with the group of each and how much of the drawing it is. A shape that no file gave an identity to is left out.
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
