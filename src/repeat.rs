// =============================================================================
// EH3D-PHOENIX-LASER - src/repeat.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - step and repeat: a drawing copied in a grid.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! Several copies of a drawing side by side, to burn a series of the same part on one piece of material. The copies stand in columns to the right of the first one and in rows above it
//! (above on the machine, whatever the direction of the y axis of the file is), with a free gap between their boxes. Nothing is arranged or turned: this is not nesting. The result is a
//! drawing again, so it goes through the same settings, limits and checks as any other.

use crate::vector::{Drawing, Source};

/// The most columns, and the most rows.
pub const MAX_SIDE: usize = 100;
/// The most copies of a grid.
pub const MAX_COPIES: usize = 400;
/// The most points all the copies may hold together.
pub const MAX_TOTAL_POINTS: usize = 2_000_000;
/// The widest gap between two copies, mm.
pub const MAX_GAP_MM: f64 = 1000.0;

/// A drawing repeated in a grid, with the size of one copy and of the whole.
#[derive(Debug, Clone)]
pub struct Repeated {
    pub drawing: Drawing,
    pub copies: usize,
    /// The width and the height of one copy, mm.
    pub one_mm: (f64, f64),
    /// The width and the height of the whole grid, mm.
    pub all_mm: (f64, f64),
}

/// `columns` by `rows` copies of `drawing` with `gap` (x, y) millimetres between their boxes. A copy keeps the layers and colours; the identity of its objects gets `~rNcM` after it, so
/// that no two objects share one (the first copy keeps the identities of the file).
pub fn grid(
    drawing: &Drawing,
    columns: usize,
    rows: usize,
    gap: (f64, f64),
) -> Result<Repeated, String> {
    if !(1..=MAX_SIDE).contains(&columns) || !(1..=MAX_SIDE).contains(&rows) {
        return Err(format!(
            "the grid is {columns} x {rows}: each side is from 1 to {MAX_SIDE}"
        ));
    }
    let copies = columns * rows;
    if !(2..=MAX_COPIES).contains(&copies) {
        return Err(format!(
            "{columns} x {rows} is {copies} copies: from 2 to {MAX_COPIES}"
        ));
    }
    for g in [gap.0, gap.1] {
        if !(g.is_finite() && (0.0..=MAX_GAP_MM).contains(&g)) {
            return Err(format!("the gap is {g} mm: it is from 0 to {MAX_GAP_MM}"));
        }
    }
    let Some((lo, hi)) = drawing.bounds() else {
        return Err("the drawing has no shape to repeat".to_string());
    };
    let points: usize = drawing.shapes.iter().map(|s| s.pts.len()).sum();
    if points.saturating_mul(copies) > MAX_TOTAL_POINTS {
        return Err(format!(
            "{copies} copies of {points} points are more than {MAX_TOTAL_POINTS} points"
        ));
    }
    let one = (hi.0 - lo.0, hi.1 - lo.1);
    let step = (one.0 + gap.0, one.1 + gap.1);
    // an SVG keeps the y axis of the page, which points down: up on the machine is a smaller y there
    let up = match drawing.source {
        Source::Svg => -1.0,
        Source::Dxf => 1.0,
    };
    let mut out = drawing.clone();
    out.page_height_mm = None;
    out.shapes = Vec::with_capacity(drawing.shapes.len() * copies);
    for r in 0..rows {
        for c in 0..columns {
            let (dx, dy) = (c as f64 * step.0, up * r as f64 * step.1);
            for shape in &drawing.shapes {
                let mut s = shape.clone();
                for p in &mut s.pts {
                    p.0 += dx;
                    p.1 += dy;
                }
                if (r, c) != (0, 0) && !s.id.is_empty() {
                    s.id = format!("{}~r{}c{}", s.id, r + 1, c + 1);
                }
                out.shapes.push(s);
            }
        }
    }
    Ok(Repeated {
        drawing: out,
        copies,
        one_mm: one,
        all_mm: (
            one.0 + (columns - 1) as f64 * step.0,
            one.1 + (rows - 1) as f64 * step.1,
        ),
    })
}
