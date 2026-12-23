// =============================================================================
// EH3D-PHOENIX-LASER - src/hpgl.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! A HP-GL plot file (`.plt`, `.hpgl`) as a drawing to cut: what the pen draws, with a layer for each pen (`pen1`, `pen2`...). The reading itself is the one of
//! `eh3d-parser-hpgl`, shared with the other programs; what it could not follow is said in the notes of the drawing.

use eh3d_parser_hpgl::{parse_bytes_with, InputLimits, ParseLimits, UNIT_MM};

use crate::vector::{Collector, Drawing, Pt, ReadOptions, Source};

/// The chords of a whole circle: enough for a circle of 100 mm of radius to stay within 0.004 mm.
const SEGMENTS: u32 = 360;

/// The most notes of the reader that are passed on.
const MAX_NOTES: usize = 20;

/// Reads the bytes of a plot file. A plot that draws nothing is an error, so that a file of another kind is not taken as an empty drawing.
pub fn read_hpgl(bytes: &[u8], opts: &ReadOptions) -> Result<Drawing, String> {
    let limits = opts.limits;
    if bytes.len() > limits.max_file_bytes {
        return Err(format!(
            "the file is larger than {} bytes (max_file_bytes)",
            limits.max_file_bytes
        ));
    }
    let plot = parse_bytes_with(
        bytes,
        SEGMENTS,
        &ParseLimits {
            max_points: limits.max_points,
            max_ms: limits.max_ms,
            ..ParseLimits::default()
        },
        &InputLimits::default(),
    )
    .map_err(|e| e.to_string())?;
    // a plot that was cut at a limit is not burnt as a part of itself
    if let Some(d) = plot.diagnostics.iter().find(|d| d.code == "limit-exceeded") {
        return Err(d.message.clone());
    }
    if plot.paths.is_empty() {
        return Err("the plot draws nothing".to_string());
    }
    let mut col = Collector::new(Source::Dxf, limits);
    for path in &plot.paths {
        let mut pts: Vec<Pt> = path
            .points
            .iter()
            .map(|&(x, y)| (f64::from(x) * UNIT_MM, f64::from(y) * UNIT_MM))
            .collect();
        let closed = pts.len() > 3 && path.points.first() == path.points.last();
        if closed {
            pts.pop();
        }
        col.push(&format!("pen{}", path.pen), None, pts, closed)?;
    }
    for d in plot.diagnostics.iter().take(MAX_NOTES) {
        col.warn(format!("line {} of the plot: {}", d.line, d.message));
    }
    if plot.diagnostics.len() > MAX_NOTES {
        col.warn("the plot has more notes than are shown");
    }
    Ok(col.finish())
}
