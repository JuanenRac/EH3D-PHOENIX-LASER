// =============================================================================
// EH3D-PHOENIX-LASER - src/density.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! How much of the beam each place of the board gets: the burning moves of a program are added up in square cells, so that a place that is burnt twice, or slowly, stands out before
//! anything is burnt. The dose of a cell is the energy it gets over its area; with no power of the laser in watts it is the time of full power over its area. It is what the program
//! says (the power of each move over the time its feed gives it): the spot of the beam, the heat that spreads and what the material does with it are not worked out.

use crate::preview::{Program, RAMP};

/// The most cells of the picture.
pub const MAX_CELLS: usize = 1_000_000;
/// The most points that the moves are cut into.
pub const MAX_SAMPLES: usize = 20_000_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Density {
    /// The side of a cell, mm.
    pub cell_mm: f64,
    /// The lower left corner of the first cell.
    pub origin: (f64, f64),
    pub columns: usize,
    pub rows: usize,
    /// The dose of each cell, row by row from the bottom: J/mm2 with `watts`, seconds of full power per mm2 without.
    pub dose: Vec<f64>,
    pub watts: Option<f64>,
    /// Burning moves with no feed: their time, and so their dose, cannot be told, and they are left out.
    pub without_feed: usize,
}

impl Density {
    pub fn peak(&self) -> f64 {
        self.dose.iter().copied().fold(0.0, f64::max)
    }

    pub fn unit(&self) -> &'static str {
        if self.watts.is_some() {
            "J/mm2"
        } else {
            "s of full power per mm2"
        }
    }

    /// Adds up the burning moves of `p` in cells of `cell_mm`, with `s_max` as full power.
    pub fn of(
        p: &Program,
        s_max: u32,
        watts: Option<f64>,
        cell_mm: f64,
    ) -> Result<Density, String> {
        if !(cell_mm.is_finite() && (0.05..=50.0).contains(&cell_mm)) {
            return Err("the side of a cell must be from 0.05 to 50 mm".into());
        }
        if s_max == 0 {
            return Err("the S of full power is needed".into());
        }
        if watts.is_some_and(|w| !(w.is_finite() && w > 0.0 && w <= 1000.0)) {
            return Err("the power of the laser must be above 0 and up to 1000 W".into());
        }
        let mut lo = (f64::INFINITY, f64::INFINITY);
        let mut hi = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for m in p.moves.iter().filter(|m| m.power > 0.0) {
            for q in [m.from, m.to] {
                lo = (lo.0.min(q.0), lo.1.min(q.1));
                hi = (hi.0.max(q.0), hi.1.max(q.1));
            }
        }
        if !(lo.0.is_finite() && hi.0.is_finite() && lo.1.is_finite() && hi.1.is_finite()) {
            return Err("the program burns nothing".into());
        }
        let count = |a: f64, b: f64| ((b - a) / cell_mm).floor() + 1.0;
        let (columns, rows) = (count(lo.0, hi.0), count(lo.1, hi.1));
        if columns * rows > MAX_CELLS as f64 {
            return Err(format!(
                "the picture would have more than {MAX_CELLS} cells: use a larger cell"
            ));
        }
        let (columns, rows) = (columns as usize, rows as usize);
        let step = cell_mm / 4.0;
        let samples: f64 = p
            .moves
            .iter()
            .filter(|m| m.power > 0.0)
            .map(|m| (m.length() / step).ceil().max(1.0))
            .sum();
        if samples > MAX_SAMPLES as f64 {
            return Err(
                "the program burns too long a way for cells of this size: use a larger cell".into(),
            );
        }
        let mut dose = vec![0.0; columns * rows];
        let mut without_feed = 0;
        let area = cell_mm * cell_mm;
        for m in p.moves.iter().filter(|m| m.power > 0.0) {
            if m.feed.is_nan() || m.feed <= 0.0 {
                without_feed += 1;
                continue;
            }
            let share = (m.power / f64::from(s_max)).min(1.0);
            let seconds = m.length() / (m.feed / 60.0);
            let total = share * seconds * watts.unwrap_or(1.0) / area;
            let parts = (m.length() / step).ceil().max(1.0) as usize;
            for k in 0..parts {
                let t = (k as f64 + 0.5) / parts as f64;
                let x = m.from.0 + (m.to.0 - m.from.0) * t;
                let y = m.from.1 + (m.to.1 - m.from.1) * t;
                let i = (((x - lo.0) / cell_mm) as usize).min(columns - 1);
                let j = (((y - lo.1) / cell_mm) as usize).min(rows - 1);
                dose[j * columns + i] += total / parts as f64;
            }
        }
        Ok(Density {
            cell_mm,
            origin: lo,
            columns,
            rows,
            dose,
            watts,
            without_feed,
        })
    }

    /// The cells as an SVG picture `width_px` wide: the darker the colour, the higher the dose, from 0 to the highest cell.
    pub fn svg(&self, title: &str, width_px: f64) -> Result<String, String> {
        if !(width_px.is_finite() && (200.0..=5000.0).contains(&width_px)) {
            return Err(format!(
                "the width of the picture is {width_px} px: it must be from 200 to 5000"
            ));
        }
        let peak = self.peak();
        let span = (
            self.columns as f64 * self.cell_mm,
            self.rows as f64 * self.cell_mm,
        );
        let (margin, top) = (30.0, 44.0);
        let scale = ((width_px - 2.0 * margin) / span.0).min(4.0 * width_px / span.1);
        let (w, h) = (span.0 * scale + 2.0 * margin, span.1 * scale + margin + top);
        let levels = RAMP.len();
        let level = |v: f64| ((v / peak * levels as f64).ceil() as usize).clamp(1, levels);
        let mut paths = vec![String::new(); levels];
        for j in 0..self.rows {
            let line = &self.dose[j * self.columns..(j + 1) * self.columns];
            let mut i = 0;
            while i < self.columns {
                if line[i] <= 0.0 {
                    i += 1;
                    continue;
                }
                let k = level(line[i]);
                let a = i;
                while i < self.columns && line[i] > 0.0 && level(line[i]) == k {
                    i += 1;
                }
                let x = margin + a as f64 * self.cell_mm * scale;
                let y = top + (self.rows - 1 - j) as f64 * self.cell_mm * scale;
                let (dx, dy) = ((i - a) as f64 * self.cell_mm * scale, self.cell_mm * scale);
                paths[k - 1].push_str(&format!("M{x:.2} {y:.2}h{dx:.2}v{dy:.2}h{:.2}z", -dx));
            }
        }
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.0}\" height=\"{h:.0}\" viewBox=\"0 0 {w:.2} {h:.2}\">\n<rect width=\"100%\" height=\"100%\" fill=\"#fbfaf7\"/>\n<text x=\"{margin}\" y=\"26\" font-family=\"sans-serif\" font-size=\"14\" fill=\"#222\">{}</text>\n",
            crate::preview::escape(&format!(
                "{title}: dose in cells of {} mm, darkest {:.4} {}",
                self.cell_mm,
                peak,
                self.unit()
            ))
        );
        for (k, d) in paths.iter().enumerate() {
            if !d.is_empty() {
                out.push_str(&format!("<path d=\"{d}\" fill=\"{}\"/>\n", RAMP[k]));
            }
        }
        out.push_str("</svg>\n");
        Ok(out)
    }
}
