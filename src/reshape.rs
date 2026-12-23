// =============================================================================
// EH3D-PHOENIX-LASER - src/reshape.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What the command line can ask of a drawing before it is planned or written: which layers are taken, how large it is and which way round it lies. The file is never changed.

use crate::vector::{Drawing, GroupBy, Pt, Source};

/// The least and the most a drawing can be scaled to, percent.
pub const SCALE_RANGE: (f64, f64) = (1.0, 10_000.0);

/// The changes asked for on the command line. Nothing asked for leaves the drawing as it is read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reshape {
    /// The only layers (or colours) that are taken; none takes all.
    pub only: Vec<String>,
    /// The layers (or colours) that are left out.
    pub skip: Vec<String>,
    /// The size in percent of the size of the file.
    pub scale_percent: Option<f64>,
    /// The quarter turns, counterclockwise as seen from above the bed.
    pub quarter_turns: u8,
    /// The mirror image, made after the turn.
    pub flip: Option<Flip>,
}

/// Which way a drawing is mirrored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flip {
    /// Left for right.
    Horizontal,
    /// Top for bottom.
    Vertical,
}

impl Reshape {
    /// Applies the changes. A layer that the drawing does not have is an error that names those it has (a layer spelt wrong must not be burnt or left out in silence), and so is
    /// a choice that leaves nothing.
    pub fn apply(&self, drawing: &mut Drawing, by: GroupBy) -> Result<(), String> {
        self.filter(drawing, by)?;
        if let Some(percent) = self.scale_percent {
            if !(SCALE_RANGE.0..=SCALE_RANGE.1).contains(&percent) {
                return Err(format!(
                    "the scale is {percent} %: it is from {} to {} %",
                    SCALE_RANGE.0, SCALE_RANGE.1
                ));
            }
            let k = percent / 100.0;
            map_points(drawing, |p| (p.0 * k, p.1 * k));
        }
        match self.quarter_turns % 4 {
            1 => map_points(drawing, |p| (-p.1, p.0)),
            2 => map_points(drawing, |p| (-p.0, -p.1)),
            3 => map_points(drawing, |p| (p.1, -p.0)),
            _ => {}
        }
        match self.flip {
            Some(Flip::Horizontal) => map_points(drawing, |p| (-p.0, p.1)),
            Some(Flip::Vertical) => map_points(drawing, |p| (p.0, -p.1)),
            None => {}
        }
        Ok(())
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

/// Moves every point with the y axis up (as it is on the machine, whatever the kind of file) and puts the drawing back with its lower left corner where it was, so that
/// a changed drawing starts where the file had it. The page of the file no longer fits it and is forgotten.
fn map_points(drawing: &mut Drawing, change: impl Fn(Pt) -> Pt) {
    let up = if drawing.source == Source::Svg {
        -1.0
    } else {
        1.0
    };
    let corner = |d: &Drawing| {
        d.shapes
            .iter()
            .flat_map(|s| s.pts.iter())
            .fold((f64::MAX, f64::MAX), |c, p| {
                (c.0.min(p.0), c.1.min(p.1 * up))
            })
    };
    let before = corner(drawing);
    for p in drawing.shapes.iter_mut().flat_map(|s| s.pts.iter_mut()) {
        let q = change((p.0, p.1 * up));
        *p = (q.0, q.1 * up);
    }
    let after = corner(drawing);
    for p in drawing.shapes.iter_mut().flat_map(|s| s.pts.iter_mut()) {
        p.0 += before.0 - after.0;
        p.1 += up * (before.1 - after.1);
    }
    drawing.page_height_mm = None;
}

/// The most copies of a drawing that can be asked for.
pub const MAX_COPIES: u32 = 200;

/// The drawing `copies` times, side by side with a millimetre between them: the parts for a layout on a sheet. Each copy has identities of its own.
pub fn copies(drawing: &Drawing, copies: u32) -> Result<Drawing, String> {
    if !(1..=MAX_COPIES).contains(&copies) {
        return Err(format!(
            "{copies} copies: they are from 1 to {MAX_COPIES}"
        ));
    }
    let Some((lo, hi)) = drawing.bounds() else {
        return Err("the drawing has no shape to copy".to_string());
    };
    let step = hi.0 - lo.0 + 1.0;
    let mut out = drawing.clone();
    for k in 1..copies {
        for shape in &drawing.shapes {
            let mut s = shape.clone();
            for p in &mut s.pts {
                p.0 += f64::from(k) * step;
            }
            if !s.id.is_empty() {
                s.id = format!("{}~n{}", s.id, k + 1);
            }
            out.shapes.push(s);
        }
    }
    Ok(out)
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}
