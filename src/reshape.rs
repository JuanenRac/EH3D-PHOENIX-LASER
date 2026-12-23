// =============================================================================
// EH3D-PHOENIX-LASER - src/reshape.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What the command line can ask of a drawing before it is planned or written: which layers are taken. The file is never changed.

use crate::vector::{Drawing, GroupBy};

/// The changes asked for on the command line. Nothing asked for leaves the drawing as it is read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reshape {
    /// The only layers (or colours) that are taken; none takes all.
    pub only: Vec<String>,
    /// The layers (or colours) that are left out.
    pub skip: Vec<String>,
}

impl Reshape {
    /// Applies the changes. A layer that the drawing does not have is an error that names those it has (a layer spelt wrong must not be burnt or left out in silence), and so is
    /// a choice that leaves nothing.
    pub fn apply(&self, drawing: &mut Drawing, by: GroupBy) -> Result<(), String> {
        self.filter(drawing, by)
    }

    fn filter(&self, drawing: &mut Drawing, by: GroupBy) -> Result<(), String> {
        if self.only.is_empty() && self.skip.is_empty() {
            return Ok(());
        }
        let keys = drawing.keys(by);
        for asked in self.only.iter().chain(&self.skip) {
            if !keys.iter().any(|k| same(k, asked)) {
                return Err(format!(
                    "the drawing has no layer '{asked}': it has {}",
                    keys.join(", ")
                ));
            }
        }
        let mut shapes = std::mem::take(&mut drawing.shapes);
        shapes.retain(|s| {
            let key = drawing.key_of(s, by);
            (self.only.is_empty() || self.only.iter().any(|n| same(&key, n)))
                && !self.skip.iter().any(|n| same(&key, n))
        });
        if shapes.is_empty() {
            return Err("the layers chosen leave nothing of the drawing".to_string());
        }
        drawing.shapes = shapes;
        Ok(())
    }
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}
