// =============================================================================
// EH3D-PHOENIX-LASER - src/raster.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The G-code of a laser that burns line by line: `M4` (dynamic power: the power follows the speed in the corners), `S0` while it travels and `S<power>` where it burns, one line
//! left to right, the next right to left. Before and after every line the head runs past the work (the overscan) so that it is at full speed when the laser turns on.

use crate::dither::Dots;
use crate::gcode_out::MODES;
use crate::image::Gray;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    /// The size of one dot, in mm.
    pub pixel_mm: f64,
    pub feed_mm_min: f64,
    /// The spindle value that is full power for the controller (`$30` of GRBL, usually 1000).
    pub s_max: u32,
    /// The part of full power that is used, from 0 to 100.
    pub power_percent: f64,
    /// How far the head runs past the work at each end of a line.
    pub overscan_mm: f64,
    /// Where the lower left corner of the engraving goes.
    pub origin: (f64, f64),
}

impl Default for Params {
    fn default() -> Self {
        Params {
            pixel_mm: 0.1,
            feed_mm_min: 3000.0,
            s_max: 1000,
            power_percent: 50.0,
            overscan_mm: 2.0,
            origin: (0.0, 0.0),
        }
    }
}

impl Params {
    pub fn validate(&self) -> Result<(), String> {
        let range = |name: &str, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && v >= lo && v <= hi {
                Ok(())
            } else {
                Err(format!("{name} is {v}: it must be from {lo} to {hi}"))
            }
        };
        range("pixel_mm", self.pixel_mm, 0.01, 5.0)?;
        range("feed_mm_min", self.feed_mm_min, 1.0, 30_000.0)?;
        range("power_percent", self.power_percent, 0.0, 100.0)?;
        range("overscan_mm", self.overscan_mm, 0.0, 50.0)?;
        range("origin x", self.origin.0, -100_000.0, 100_000.0)?;
        range("origin y", self.origin.1, -100_000.0, 100_000.0)?;
        if self.s_max == 0 || self.s_max > 100_000 {
            return Err(format!(
                "s_max is {}: it must be from 1 to 100000",
                self.s_max
            ));
        }
        Ok(())
    }

    pub fn power(&self) -> u32 {
        crate::safety::spindle(self.s_max, self.power_percent)
    }
}

/// The run-up that a head needs to be at `feed_mm_min` with an acceleration of `accel_mm_s2`: v^2 / 2a.
pub fn overscan_for(feed_mm_min: f64, accel_mm_s2: f64) -> Result<f64, String> {
    if !(feed_mm_min.is_finite()
        && feed_mm_min > 0.0
        && accel_mm_s2.is_finite()
        && accel_mm_s2 > 0.0)
    {
        return Err("the feed and the acceleration must be more than 0".into());
    }
    let v = feed_mm_min / 60.0;
    Ok(v * v / (2.0 * accel_mm_s2))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Engraving {
    pub gcode: String,
    /// Lines of dots that have something to burn.
    pub rows: usize,
    /// Runs of dots that are burned.
    pub runs: usize,
    pub burn_mm: f64,
    /// The time of the burning and the travelling at the feed, without the corners.
    pub seconds: f64,
}

use crate::gcode_out::number as n;

/// The largest shift of the lines that run from right to left.
pub const MAX_SCAN_OFFSET_MM: f64 = 2.0;

/// How the lines of a picture are burnt, apart from the laser itself. With the default nothing is changed.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sweep {
    /// Every line runs from left to right, and the head comes back with the laser off.
    pub one_way: bool,
    /// The lines that run from right to left are written this far to the right (to the left when negative), to make up for the lag of the laser and the play of the belts.
    pub scan_offset_mm: f64,
    /// Every run of burnt dots is this much shorter (half at each end), for a beam that is wider than the dot.
    pub dot_correction_mm: f64,
}

impl Sweep {
    pub fn validate(&self, pixel_mm: f64) -> Result<(), String> {
        let o = self.scan_offset_mm;
        if !(o.is_finite() && o.abs() <= MAX_SCAN_OFFSET_MM) {
            return Err(format!(
                "scan_offset_mm is {o}: it must be from -{MAX_SCAN_OFFSET_MM} to {MAX_SCAN_OFFSET_MM}"
            ));
        }
        let d = self.dot_correction_mm;
        // at most half a dot, so that no dot shrinks to a burn with the head standing
        if !(d.is_finite() && d >= 0.0 && d <= pixel_mm / 2.0 + 1e-9) {
            return Err(format!(
                "dot_correction_mm is {d}: it must be from 0 to half the size of a dot ({})",
                pixel_mm / 2.0
            ));
        }
        Ok(())
    }
}

/// The `S` of every dot of a picture, `None` where the laser does not burn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cells {
    pub w: usize,
    pub h: usize,
    pub s: Vec<Option<u32>>,
}

impl Cells {
    /// Every burnt dot at the power of the parameters.
    pub fn of_dots(dots: &Dots, p: &Params) -> Cells {
        let s = p.power();
        Cells {
            w: dots.w,
            h: dots.h,
            s: dots.burn.iter().map(|b| b.then_some(s)).collect(),
        }
    }

    /// The power of every dot from its grey level: black burns at the power of the parameters, white is not burnt, and a level between them burns in proportion from `min_percent`
    /// up to that power. A dot whose power is less than one step of `S` is not burnt.
    pub fn grayscale(img: &Gray, p: &Params, min_percent: f64) -> Result<Cells, String> {
        p.validate()?;
        if !(min_percent.is_finite() && min_percent >= 0.0 && min_percent <= p.power_percent) {
            return Err(format!(
                "min_power_percent is {min_percent}: it must be from 0 to the power of the engraving ({})",
                p.power_percent
            ));
        }
        let table: Vec<Option<u32>> = (0..=255u32)
            .map(|level| {
                if level == 255 {
                    return None;
                }
                let dark = f64::from(255 - level) / 255.0;
                let percent = min_percent + (p.power_percent - min_percent) * dark;
                Some(crate::safety::spindle(p.s_max, percent)).filter(|s| *s > 0)
            })
            .collect();
        Ok(Cells {
            w: img.w,
            h: img.h,
            s: img.data.iter().map(|&v| table[usize::from(v)]).collect(),
        })
    }

    pub fn burnt(&self) -> usize {
        self.s.iter().filter(|s| s.is_some()).count()
    }
}

pub fn engrave(dots: &Dots, p: &Params) -> Result<Engraving, String> {
    engrave_cells(&Cells::of_dots(dots, p), p, &Sweep::default())
}

/// The program of a picture whose dots already have their power.
pub fn engrave_cells(cells: &Cells, p: &Params, sweep: &Sweep) -> Result<Engraving, String> {
    p.validate()?;
    sweep.validate(p.pixel_mm)?;
    if cells.s.len() != cells.w * cells.h {
        return Err("the dots do not fill the picture".into());
    }
    if cells.s.iter().flatten().any(|&s| s > p.s_max) {
        return Err("a dot has more power than full power".into());
    }
    let mut g = format!("{MODES}M4 S0\nF{}\n", n(p.feed_mm_min)?);
    let (mut rows, mut runs, mut burn_mm, mut travel_mm) = (0usize, 0usize, 0.0f64, 0.0f64);
    let mut head_x = p.origin.0;
    let mut burning = false;
    for y in 0..cells.h {
        // the runs of dots that touch, each cut where the power changes, in the order of the x axis: (first dot, dot after the last, S)
        let line = &cells.s[y * cells.w..(y + 1) * cells.w];
        let mut found: Vec<Vec<(usize, usize, u32)>> = Vec::new();
        let mut x = 0;
        while x < cells.w {
            if line[x].is_none() {
                x += 1;
                continue;
            }
            let mut island = Vec::new();
            while let Some(s) = line.get(x).copied().flatten() {
                let a = x;
                while line.get(x).copied().flatten() == Some(s) {
                    x += 1;
                }
                island.push((a, x, s));
            }
            found.push(island);
        }
        if found.is_empty() {
            continue;
        }
        let right_to_left = !sweep.one_way && rows % 2 == 1;
        rows += 1;
        let ypos = p.origin.1 + (cells.h - 1 - y) as f64 * p.pixel_mm;
        let shift = if right_to_left {
            sweep.scan_offset_mm
        } else {
            0.0
        };
        let at = |i: usize| p.origin.0 + i as f64 * p.pixel_mm + shift;
        let half = sweep.dot_correction_mm / 2.0;
        let mut ordered: Vec<(f64, f64, u32)> = Vec::new();
        for island in &found {
            let last = island.len() - 1;
            for (k, &(a, b, s)) in island.iter().enumerate() {
                let from = at(a) + if k == 0 { half } else { 0.0 };
                let to = at(b) - if k == last { half } else { 0.0 };
                ordered.push((from, to, s));
            }
        }
        if right_to_left {
            ordered.reverse();
            for run in &mut ordered {
                *run = (run.1, run.0, run.2);
            }
        }
        let dir = if right_to_left { -1.0 } else { 1.0 };
        let first = ordered[0].0;
        let approach = first - dir * p.overscan_mm;
        travel_mm += (approach - head_x).abs();
        // the power is put to zero before the rapid move, so that no G0 travels with a power still set
        if burning {
            g.push_str("S0\n");
            burning = false;
        }
        g.push_str(&format!("G0 X{} Y{}\n", n(approach)?, n(ypos)?));
        if p.overscan_mm > 0.0 {
            g.push_str(&format!("G1 X{} S0\n", n(first)?));
            travel_mm += p.overscan_mm;
        }
        let mut here = first;
        for &(from, to, s) in &ordered {
            if (from - here).abs() > 1e-9 {
                g.push_str(&format!("G1 X{} S0\n", n(from)?));
                travel_mm += (from - here).abs();
            }
            g.push_str(&format!("G1 X{} S{s}\n", n(to)?));
            burning = s != 0;
            burn_mm += (to - from).abs();
            runs += 1;
            here = to;
        }
        let end = here + dir * p.overscan_mm;
        if p.overscan_mm > 0.0 {
            g.push_str(&format!("G1 X{} S0\n", n(end)?));
            burning = false;
            travel_mm += p.overscan_mm;
        }
        head_x = end;
    }
    g.push_str("M5\nM2\n");
    Ok(Engraving {
        gcode: g,
        rows,
        runs,
        burn_mm,
        seconds: (burn_mm + travel_mm) / (p.feed_mm_min / 60.0),
    })
}
