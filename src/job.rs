// =============================================================================
// EH3D-PHOENIX-LASER - src/job.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - where the work starts, the frame that holds it and how long it takes.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! Three questions that a person asks before the work is run, answered without touching a machine.
//!
//! Where does the work go? The work is placed by one of its nine anchor points (a corner, the middle of a side or the centre of its box), and that point goes to the origin of the machine
//! (`origin_x_mm` and `origin_y_mm` of `[machine]`); `align = page` keeps the drawing where it was drawn instead (an absolute start) and the anchor does not matter then. Which rectangle does
//! the head trace to show it? The box of the work, `margin_mm` of `[frame]` larger on every side, traced with the laser off (the program written here never sets a power), and refused when it
//! would leave the bed. How long does it take? A range: its low end is every move at its own feed with no braking at all, and its high end is the time of the preview of the program, which also
//! brakes and speeds up at every corner at `accel_mm_s2` of `[job]`; the program already holds every pass, so the passes of a layer are in both. Nothing here sends anything to a machine.
//!
//! A fourth thing is for a work that is larger than the bed: [`split_program`] cuts the program of a job into the programs of a grid of zones, to be burnt in turns with the work moved under the head.

use crate::cut;
use crate::frame::{self, Frame};
use crate::gcode_out::number as n;
use crate::gcode_out::MODES;
use crate::preview;
use crate::vconfig::Settings;
use crate::vector::{dist, Drawing, Pt};

/// The nine points of the box of the work that can be put at the origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    BottomLeft,
    Bottom,
    BottomRight,
    Left,
    Center,
    Right,
    TopLeft,
    Top,
    TopRight,
}

impl Anchor {
    /// Every anchor, in the order the words below are listed.
    pub const ALL: [Anchor; 9] = [
        Anchor::BottomLeft,
        Anchor::Bottom,
        Anchor::BottomRight,
        Anchor::Left,
        Anchor::Center,
        Anchor::Right,
        Anchor::TopLeft,
        Anchor::Top,
        Anchor::TopRight,
    ];

    /// The word of the settings file.
    pub fn word(self) -> &'static str {
        match self {
            Anchor::BottomLeft => "bottom_left",
            Anchor::Bottom => "bottom",
            Anchor::BottomRight => "bottom_right",
            Anchor::Left => "left",
            Anchor::Center => "center",
            Anchor::Right => "right",
            Anchor::TopLeft => "top_left",
            Anchor::Top => "top",
            Anchor::TopRight => "top_right",
        }
    }

    /// The anchor a word names (capitals, spaces and hyphens do not matter).
    pub fn from_word(word: &str) -> Option<Anchor> {
        let w = word.trim().to_ascii_lowercase().replace(['-', ' '], "_");
        Anchor::ALL.into_iter().find(|a| a.word() == w)
    }

    /// The point of a box (its lower left and upper right corners) that this anchor names.
    pub fn point(self, lo: Pt, hi: Pt) -> Pt {
        let x = match self {
            Anchor::BottomLeft | Anchor::Left | Anchor::TopLeft => lo.0,
            Anchor::Bottom | Anchor::Center | Anchor::Top => (lo.0 + hi.0) / 2.0,
            Anchor::BottomRight | Anchor::Right | Anchor::TopRight => hi.0,
        };
        let y = match self {
            Anchor::BottomLeft | Anchor::Bottom | Anchor::BottomRight => lo.1,
            Anchor::Left | Anchor::Center | Anchor::Right => (lo.1 + hi.1) / 2.0,
            Anchor::TopLeft | Anchor::Top | Anchor::TopRight => hi.1,
        };
        (x, y)
    }
}

/// The `[job]` section of the settings file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JobSettings {
    /// The point of the box of the work that goes to the origin of the machine.
    pub anchor: Anchor,
    /// The acceleration of the head (mm/s2) that the time of the work counts at every corner.
    pub accel_mm_s2: f64,
}

impl Default for JobSettings {
    fn default() -> Self {
        JobSettings {
            anchor: Anchor::BottomLeft,
            accel_mm_s2: preview::Options::default().accel_mm_s2,
        }
    }
}

impl JobSettings {
    pub fn validate(&self) -> Result<(), String> {
        if self.accel_mm_s2.is_finite() && (1.0..=100_000.0).contains(&self.accel_mm_s2) {
            Ok(())
        } else {
            Err(format!(
                "job accel_mm_s2 is {}: it must be from 1 to 100000",
                self.accel_mm_s2
            ))
        }
    }
}

/// The rectangle that the head traces to show where the work lands, with the program that traces it.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkFrame {
    pub frame: Frame,
    /// The G-code of the frame: the laser is never turned on.
    pub gcode: String,
}

/// The box of the work as the plan places it (the shapes of the layers that are not skipped), or `None` when there is nothing to work.
pub fn work_box(drawing: &Drawing, s: &Settings) -> Option<(Pt, Pt)> {
    crate::vector::bounds_of(
        cut::placed_paths(drawing, s)
            .into_iter()
            .flat_map(|(_, pts, _)| pts),
    )
}

/// The frame of the work: its box, `margin_mm` of `[frame]` larger, traced `laps` times at the feed of `[frame]` with the laser off. A frame outside the bed is an error and nothing is cut down.
pub fn work_frame(drawing: &Drawing, s: &Settings) -> Result<WorkFrame, String> {
    s.validate()?;
    let (lo, hi) = work_box(drawing, s)
        .ok_or("there is nothing to frame: every layer is skipped or the drawing is empty")?;
    let (lo, hi) = frame::grow(lo, hi, s.frame.margin_mm);
    let f = Frame {
        lo,
        hi,
        feed_mm_min: s.frame.feed_mm_min,
        laps: s.frame.laps,
        s_max: s.machine.s_max,
        pilot_s: 0,
    };
    let gcode = frame::gcode(&f, s.machine.bed_mm)?;
    Ok(WorkFrame { frame: f, gcode })
}

/// How long the work takes, as a range, and where the time goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Estimate {
    /// Every move at its own feed (the rapid moves at the rapid speed) with no braking at all: the least the work can take.
    pub low_seconds: f64,
    /// The time of the preview of the program, which brakes and speeds up at every corner at the acceleration of `[job]`.
    pub high_seconds: f64,
    /// The part of the high time in which the laser burns.
    pub burn_seconds: f64,
    /// The acceleration the high time was worked out with (mm/s2).
    pub accel_mm_s2: f64,
    /// The time of each operation (a layer or a sub-layer) with its passes, in the order it is worked.
    pub operations: Vec<OperationTime>,
}

/// The time of one operation.
#[derive(Debug, Clone, PartialEq)]
pub struct OperationTime {
    /// The name the program writes in its comment: `red` or `red/outline`.
    pub name: String,
    pub passes: u32,
    /// With the braking at the corners.
    pub seconds: f64,
}

/// The time of a straight move from rest to rest at a feed (mm/min) and an acceleration (mm/s2): it speeds up, runs at the feed and brakes, and a move too short to reach the feed
/// speeds up to half of its length and brakes for the rest.
pub fn ramp_seconds(distance_mm: f64, feed_mm_min: f64, accel_mm_s2: f64) -> f64 {
    if !(distance_mm.is_finite() && distance_mm > 0.0 && feed_mm_min > 0.0 && accel_mm_s2 > 0.0) {
        return 0.0;
    }
    let v = feed_mm_min / 60.0;
    let to_speed = v * v / accel_mm_s2;
    if distance_mm >= to_speed {
        distance_mm / v + v / accel_mm_s2
    } else {
        2.0 * (distance_mm / accel_mm_s2).sqrt()
    }
}

/// The time of a program with no braking: each move at its own feed, a rapid move or one with no feed at the rapid speed.
pub fn flat_seconds(p: &preview::Program, rapid_mm_min: f64) -> f64 {
    p.moves
        .iter()
        .map(|m| {
            let speed = if m.rapid || m.feed <= 0.0 {
                rapid_mm_min
            } else {
                m.feed
            };
            m.length() / (speed / 60.0)
        })
        .sum()
}

/// How long a drawing takes with the settings given: the whole work is planned once, as it would be written, and read back.
pub fn estimate(drawing: &Drawing, s: &Settings) -> Result<Estimate, String> {
    s.validate()?;
    let planned = cut::plan(drawing, s)?;
    let options = preview::Options {
        accel_mm_s2: s.job.accel_mm_s2,
        rapid_mm_min: s.machine.rapid_mm_min,
        ..preview::Options::default()
    };
    let program = preview::read(&planned.gcode);
    let report = preview::analyse(&program, &options)?;
    let order = crate::sublayers::execution_order(drawing, s);
    let operations = cut::layer_times(drawing, s, s.job.accel_mm_s2)?
        .into_iter()
        .map(|t| {
            let passes = order
                .iter()
                .find(|op| cut::comment_text(&op.name()) == t.key)
                .map_or(1, |op| op.params.passes);
            OperationTime {
                name: t.key,
                passes,
                seconds: t.seconds,
            }
        })
        .collect();
    Ok(Estimate {
        low_seconds: flat_seconds(&program, s.machine.rapid_mm_min),
        high_seconds: report.seconds,
        burn_seconds: report.burn_seconds,
        accel_mm_s2: s.job.accel_mm_s2,
        operations,
    })
}

impl Estimate {
    /// The range in words: `1 min 05 s to 1 min 20 s`.
    pub fn range_text(&self) -> String {
        format!(
            "{} to {}",
            preview::clock(self.low_seconds),
            preview::clock(self.high_seconds)
        )
    }
}

/// The most zones a job is split into.
pub const MAX_ZONES: usize = 400;

/// The most moves of a program that are split.
pub const MAX_SPLIT_MOVES: usize = 2_000_000;

/// The smallest and the largest side of a zone (mm).
pub const MIN_ZONE_MM: f64 = 1.0;
pub const MAX_ZONE_MM: f64 = 10_000.0;

/// Two points closer than this (mm) are one.
const SAME_MM: f64 = 1e-9;

/// One zone of a job that is split to be burnt in turns (a piece of material larger than the bed, or a work that is moved under the head).
#[derive(Debug, Clone, PartialEq)]
pub struct SplitZone {
    /// The row, from the bottom, and the column, from the left, of the zone, counted from 1.
    pub row: usize,
    pub col: usize,
    /// The part of the work that the zone holds: its lower left and upper right corner, in the coordinates of the whole work.
    pub lo: Pt,
    pub hi: Pt,
    /// The place of the machine where the lower left corner of the zone is burnt; it is the same for every zone, so that the work is moved under the head between zones.
    pub at: Pt,
    /// The program of the zone, as `cut::plan_unmoded` writes a program: `M4`, the laser off while the head travels, `M5` and `M2` at the end.
    pub gcode: String,
    /// The length that the zone burns (mm).
    pub burn_mm: f64,
}

/// One move of a program as it is read.
struct SplitMove {
    linear: bool,
    from: Pt,
    to: Pt,
    s: f64,
    f: f64,
}

enum SplitStep {
    Move(SplitMove),
    Focus(f64),
    /// The air assist from here on: 7 or 8 (the word that turned it on), 0 when it is off.
    Air(u8),
}

/// Reads a program of the kind `cut::plan_unmoded` writes into its moves: the modal `G`, `S` and `F` are resolved, a word that the program does not write is an error.
fn split_steps(gcode: &str, start: Pt) -> Result<Vec<SplitStep>, String> {
    let mut steps: Vec<SplitStep> = Vec::new();
    let (mut pos, mut s, mut f) = (start, 0.0_f64, 0.0_f64);
    let mut mode: Option<bool> = None;
    for (number, raw) in gcode.lines().enumerate() {
        let line = raw.split(';').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let at = number + 1;
        let (mut x, mut y, mut z): (Option<f64>, Option<f64>, Option<f64>) = (None, None, None);
        for token in line.split_whitespace() {
            let mut chars = token.chars();
            let letter = chars.next().unwrap_or(' ').to_ascii_uppercase();
            let v: f64 = chars
                .as_str()
                .parse()
                .map_err(|_| format!("line {at}: '{token}' is not a word of the program"))?;
            if !v.is_finite() {
                return Err(format!("line {at}: '{token}' is not a finite number"));
            }
            let code = if v.fract() == 0.0 && v.abs() < 1000.0 {
                v as i64
            } else {
                -1
            };
            match (letter, code) {
                ('G', 0) => mode = Some(false),
                ('G', 1) => mode = Some(true),
                ('G', 21) | ('G', 90) | ('G', 54) | ('G', 94) | ('M', 2) | ('M', 4) | ('M', 5) => {}
                ('M', 7) => steps.push(SplitStep::Air(7)),
                ('M', 8) => steps.push(SplitStep::Air(8)),
                ('M', 9) => steps.push(SplitStep::Air(0)),
                ('X', _) => x = Some(v),
                ('Y', _) => y = Some(v),
                ('Z', _) => z = Some(v),
                ('F', _) => f = v,
                ('S', _) => s = v,
                _ => {
                    return Err(format!(
                        "line {at}: '{token}' is not a word that a program can be split at"
                    ))
                }
            }
        }
        if let Some(z) = z {
            if x.is_some() || y.is_some() {
                return Err(format!("line {at}: a move of Z together with X or Y"));
            }
            steps.push(SplitStep::Focus(z));
        } else if x.is_some() || y.is_some() {
            let to = (x.unwrap_or(pos.0), y.unwrap_or(pos.1));
            let linear = mode.ok_or_else(|| format!("line {at}: a move before G0 or G1"))?;
            if !linear && s > 0.0 {
                return Err(format!("line {at}: a rapid move with the laser on"));
            }
            steps.push(SplitStep::Move(SplitMove {
                linear,
                from: pos,
                to,
                s,
                f,
            }));
            pos = to;
        }
        if steps.len() > MAX_SPLIT_MOVES {
            return Err(format!(
                "the program has more than {MAX_SPLIT_MOVES} moves: it is not split"
            ));
        }
    }
    Ok(steps)
}

/// The part of the segment `a` to `b` that is inside the box `lo` to `hi` (a side of the box may be infinite): its two ends, or none.
fn clip_segment(a: Pt, b: Pt, lo: Pt, hi: Pt) -> Option<(Pt, Pt)> {
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    let d = (b.0 - a.0, b.1 - a.1);
    for (p, q) in [
        (-d.0, a.0 - lo.0),
        (d.0, hi.0 - a.0),
        (-d.1, a.1 - lo.1),
        (d.1, hi.1 - a.1),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                t0 = t0.max(r);
            } else {
                if r < t0 {
                    return None;
                }
                t1 = t1.min(r);
            }
        }
    }
    // the ends of the move itself are given exactly as they were, and a point in between is held inside the box
    let at = |t: f64| {
        if t <= 0.0 {
            a
        } else if t >= 1.0 {
            b
        } else {
            (
                (a.0 + t * d.0).clamp(lo.0, hi.0),
                (a.1 + t * d.1).clamp(lo.1, hi.1),
            )
        }
    };
    Some((at(t0), at(t1)))
}

/// The cell of a row or a column that holds a coordinate (0 to `count - 1`).
fn cell_of(v: f64, base: f64, size: f64, count: usize) -> usize {
    let i = ((v - base) / size).floor();
    if i <= 0.0 {
        0
    } else {
        (i as usize).min(count - 1)
    }
}

/// The program of one zone as it is written.
struct ZoneOut {
    g: String,
    head: Option<Pt>,
    s: f64,
    f: f64,
    z: Option<f64>,
    air: u8,
    shift: Pt,
    burn_mm: f64,
}

impl ZoneOut {
    /// A move of the zone from `a` to `b` at the power `s` and the feed `f`: the head travels to `a` with the laser off first when it is not there, and the focus is where the work has it.
    fn put(
        &mut self,
        a: Pt,
        b: Pt,
        s: f64,
        f: f64,
        focus: Option<f64>,
        air: u8,
    ) -> Result<(), String> {
        let shifted = |p: Pt| (p.0 + self.shift.0, p.1 + self.shift.1);
        let (sa, sb) = (shifted(a), shifted(b));
        if self.head.is_none_or(|h| dist(h, a) > SAME_MM) {
            self.g
                .push_str(&format!("G0 X{} Y{} S0\n", n(sa.0)?, n(sa.1)?));
            self.s = 0.0;
        }
        if let Some(z) = focus {
            if self.z != Some(z) {
                self.g.push_str(&format!("G0 Z{} S0\n", n(z)?));
                self.s = 0.0;
                self.z = Some(z);
            }
        }
        if air != self.air {
            let word = if air == 0 { 9 } else { air };
            self.g.push_str(&format!("M{word}\n"));
            self.air = air;
        }
        if f > 0.0 && (f - self.f).abs() > 1e-9 {
            self.g.push_str(&format!("F{}\n", n(f)?));
            self.f = f;
        }
        self.g.push_str(&format!("G1 X{} Y{}", n(sb.0)?, n(sb.1)?));
        if (s - self.s).abs() > 1e-9 {
            self.g.push_str(&format!(" S{}", n(s)?));
            self.s = s;
        }
        self.g.push('\n');
        self.head = Some(b);
        if s > 0.0 {
            self.burn_mm += dist(a, b);
        }
        Ok(())
    }
}

/// Splits a program that `cut::plan_unmoded` wrote into the programs of the zones of a grid whose cells are `zone_w` by `zone_h` mm, the first one at the lower left corner of what the
/// program burns. Every move is cut where it crosses the line between two zones and each part goes to the zone that holds it (a move along the line is burnt once, by the zone above or to
/// the right of it); the head travels to where each part starts with the laser off, and the programs of the zones are moved so that every zone is burnt at the place where the first one is: the
/// work is moved under the head between them. A zone that burns nothing is not given. The zones come by rows from the bottom, each from the left. A work that fits one zone, more than
/// [`MAX_ZONES`] zones, a side outside [`MIN_ZONE_MM`] to [`MAX_ZONE_MM`], a program that burns nothing and a word that the program does not write are errors. `start` is where the
/// head is before the first move. A cut that crosses a line between two zones is not made again at the line, so the pieces must be set side by side with the care that the person takes at
/// any join: nothing is done about the width of the beam or the play of the material.
pub fn split_program(
    gcode: &str,
    start: Pt,
    zone_w: f64,
    zone_h: f64,
) -> Result<Vec<SplitZone>, String> {
    for (name, v) in [("width", zone_w), ("height", zone_h)] {
        if !(v.is_finite() && (MIN_ZONE_MM..=MAX_ZONE_MM).contains(&v)) {
            return Err(format!(
                "the {name} of a zone is {v} mm: it must be from {MIN_ZONE_MM} to {MAX_ZONE_MM}"
            ));
        }
    }
    let steps = split_steps(gcode, start)?;
    let burning = steps.iter().filter_map(|st| match st {
        SplitStep::Move(m) if m.linear && m.s > 0.0 => Some([m.from, m.to]),
        _ => None,
    });
    let (lo, hi) = crate::vector::bounds_of(burning.flatten())
        .ok_or("the program burns nothing: there is nothing to split")?;
    let cols = (((hi.0 - lo.0) / zone_w) - 1e-9).ceil().max(1.0) as usize;
    let rows = (((hi.1 - lo.1) / zone_h) - 1e-9).ceil().max(1.0) as usize;
    let count = (cols as u64).saturating_mul(rows as u64);
    if count == 1 {
        return Err(format!(
            "the work is {:.1} x {:.1} mm and fits one zone of {zone_w} x {zone_h} mm: there is nothing to split",
            hi.0 - lo.0,
            hi.1 - lo.1
        ));
    }
    if count > MAX_ZONES as u64 {
        return Err(format!(
            "{cols} x {rows} zones are more than {MAX_ZONES}: use bigger zones"
        ));
    }
    let mut zones: Vec<ZoneOut> = Vec::with_capacity(cols * rows);
    for row in 0..rows {
        for col in 0..cols {
            zones.push(ZoneOut {
                g: format!("{MODES}M4 S0\n"),
                head: None,
                s: 0.0,
                f: 0.0,
                z: None,
                air: 0,
                shift: (-(col as f64) * zone_w, -(row as f64) * zone_h),
                burn_mm: 0.0,
            });
        }
    }
    let mut focus: Option<f64> = None;
    let mut air = 0u8;
    for step in &steps {
        let m = match step {
            SplitStep::Focus(z) => {
                focus = Some(*z);
                continue;
            }
            SplitStep::Air(word) => {
                air = *word;
                continue;
            }
            SplitStep::Move(m) if m.linear => m,
            SplitStep::Move(_) => continue,
        };
        if dist(m.from, m.to) <= SAME_MM {
            continue;
        }
        // one zone more on each side is tried, so that a rounding of the division never loses a move that lies on a line between two zones: the clip says which zones it is in
        let c0 = cell_of(m.from.0.min(m.to.0), lo.0, zone_w, cols).saturating_sub(1);
        let c1 = (cell_of(m.from.0.max(m.to.0), lo.0, zone_w, cols) + 1).min(cols - 1);
        let r0 = cell_of(m.from.1.min(m.to.1), lo.1, zone_h, rows).saturating_sub(1);
        let r1 = (cell_of(m.from.1.max(m.to.1), lo.1, zone_h, rows) + 1).min(rows - 1);
        for row in r0..=r1 {
            for col in c0..=c1 {
                let line = |k: usize, base: f64, size: f64| base + k as f64 * size;
                let box_lo = (
                    if col == 0 {
                        f64::NEG_INFINITY
                    } else {
                        line(col, lo.0, zone_w)
                    },
                    if row == 0 {
                        f64::NEG_INFINITY
                    } else {
                        line(row, lo.1, zone_h)
                    },
                );
                let box_hi = (
                    if col + 1 == cols {
                        f64::INFINITY
                    } else {
                        line(col + 1, lo.0, zone_w)
                    },
                    if row + 1 == rows {
                        f64::INFINITY
                    } else {
                        line(row + 1, lo.1, zone_h)
                    },
                );
                let Some((p, q)) = clip_segment(m.from, m.to, box_lo, box_hi) else {
                    continue;
                };
                if dist(p, q) <= SAME_MM {
                    continue;
                }
                // a piece along the upper or the right line of a zone belongs to the next zone
                let on_right = col + 1 < cols
                    && (p.0 - box_hi.0).abs() <= SAME_MM
                    && (q.0 - box_hi.0).abs() <= SAME_MM;
                let on_top = row + 1 < rows
                    && (p.1 - box_hi.1).abs() <= SAME_MM
                    && (q.1 - box_hi.1).abs() <= SAME_MM;
                if on_right || on_top {
                    continue;
                }
                zones[row * cols + col].put(p, q, m.s, m.f, focus, air)?;
            }
        }
    }
    let mut out: Vec<SplitZone> = Vec::new();
    for (i, z) in zones.into_iter().enumerate() {
        if z.burn_mm <= SAME_MM {
            continue;
        }
        let (row, col) = (i / cols, i % cols);
        let zone_lo = (lo.0 + col as f64 * zone_w, lo.1 + row as f64 * zone_h);
        out.push(SplitZone {
            row: row + 1,
            col: col + 1,
            lo: zone_lo,
            hi: (
                (zone_lo.0 + zone_w).min(hi.0),
                (zone_lo.1 + zone_h).min(hi.1),
            ),
            at: lo,
            gcode: format!("{}{}M5\nM2\n", z.g, if z.air == 0 { "" } else { "M9\n" }),
            burn_mm: z.burn_mm,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_anchors_name_nine_points_of_a_box() {
        let (lo, hi) = ((10.0, 20.0), (30.0, 60.0));
        let want = [
            (10.0, 20.0),
            (20.0, 20.0),
            (30.0, 20.0),
            (10.0, 40.0),
            (20.0, 40.0),
            (30.0, 40.0),
            (10.0, 60.0),
            (20.0, 60.0),
            (30.0, 60.0),
        ];
        for (a, w) in Anchor::ALL.into_iter().zip(want) {
            assert_eq!(a.point(lo, hi), w, "{}", a.word());
            assert_eq!(Anchor::from_word(a.word()), Some(a));
        }
        assert_eq!(Anchor::from_word(" Top-Left "), Some(Anchor::TopLeft));
        assert_eq!(Anchor::from_word("middle"), None);
    }

    #[test]
    fn a_short_move_never_reaches_the_feed_and_a_long_one_runs_at_it() {
        // 600 mm/min = 10 mm/s; at 100 mm/s2 it takes 0.5 mm to reach the feed
        let long = ramp_seconds(100.0, 600.0, 100.0);
        assert!((long - (10.0 + 0.1)).abs() < 1e-9, "{long}");
        let short = ramp_seconds(0.1, 600.0, 100.0);
        assert!((short - 2.0 * (0.1f64 / 100.0).sqrt()).abs() < 1e-12);
        // the short move takes less than the feed alone would say plus the braking, and more than the feed alone
        assert!(short > 0.1 / 10.0);
        for bad in [0.0, -1.0, f64::NAN] {
            assert_eq!(ramp_seconds(bad, 600.0, 100.0), 0.0);
        }
        assert_eq!(ramp_seconds(5.0, 0.0, 100.0), 0.0);
    }

    #[test]
    fn the_acceleration_has_a_range() {
        assert!(JobSettings::default().validate().is_ok());
        for bad in [0.0, 0.5, 100_001.0, f64::NAN] {
            let j = JobSettings {
                accel_mm_s2: bad,
                ..JobSettings::default()
            };
            assert!(j.validate().is_err(), "{bad}");
        }
    }

    const SQUARE_PROGRAM: &str = "G21\nG90\nM4 S0\nF600\nG0 X0 Y0 S0\nG1 X20 Y0 S500\nG1 X20 Y20\nG1 X0 Y20\nG1 X0 Y0\nM5\nM2\n";

    #[test]
    fn a_square_is_split_in_two_zones_that_hold_the_pieces_of_its_sides() {
        let zones = split_program(SQUARE_PROGRAM, (0.0, 0.0), 10.0, 30.0).unwrap();
        assert_eq!(zones.len(), 2);
        assert_eq!((zones[0].row, zones[0].col), (1, 1));
        assert_eq!((zones[1].row, zones[1].col), (1, 2));
        assert_eq!(
            zones[0].gcode,
            "G21\nG90\nG54\nG94\nM4 S0\nG0 X0 Y0 S0\nF600\nG1 X10 Y0 S500\nG0 X10 Y20 S0\nG1 X0 Y20 S500\nG1 X0 Y0\nM5\nM2\n"
        );
        // the second zone is moved so that it is burnt where the first one is
        assert_eq!(
            zones[1].gcode,
            "G21\nG90\nG54\nG94\nM4 S0\nG0 X0 Y0 S0\nF600\nG1 X10 Y0 S500\nG1 X10 Y20\nG1 X0 Y20\nM5\nM2\n"
        );
        assert_eq!((zones[0].burn_mm, zones[1].burn_mm), (40.0, 40.0));
        assert_eq!((zones[0].lo, zones[0].hi), ((0.0, 0.0), (10.0, 20.0)));
        assert_eq!((zones[1].lo, zones[1].hi), ((10.0, 0.0), (20.0, 20.0)));
        assert_eq!((zones[0].at, zones[1].at), ((0.0, 0.0), (0.0, 0.0)));
    }

    #[test]
    fn a_move_along_the_line_between_two_zones_is_burnt_once() {
        let program = "G21\nG90\nM4 S0\nF600\nG0 X0 Y0 S0\nG1 X20 Y0 S500\nG0 X10 Y0 S0\nG1 X10 Y10 S500\nM5\nM2\n";
        let zones = split_program(program, (0.0, 0.0), 10.0, 30.0).unwrap();
        assert_eq!(zones.len(), 2);
        assert_eq!(zones[0].burn_mm, 10.0);
        assert_eq!(zones[1].burn_mm, 20.0);
    }

    #[test]
    fn the_focus_is_set_again_in_every_zone_with_the_laser_off() {
        let program = "G21\nG90\nM4 S0\nF600\nG0 X0 Y0 S0\nG0 Z-1\nG1 X20 Y0 S500\nM5\nM2\n";
        let zones = split_program(program, (0.0, 0.0), 10.0, 30.0).unwrap();
        assert_eq!(zones.len(), 2);
        for z in &zones {
            assert!(
                z.gcode
                    .contains("G0 X0 Y0 S0\nG0 Z-1 S0\nF600\nG1 X10 Y0 S500\n"),
                "{}",
                z.gcode
            );
        }
    }

    #[test]
    fn what_cannot_be_split_is_refused_and_says_why() {
        let err =
            |program: &str, w: f64, h: f64| split_program(program, (0.0, 0.0), w, h).unwrap_err();
        assert!(err(SQUARE_PROGRAM, 30.0, 30.0).contains("nothing to split"));
        for bad in [0.5, 20_000.0, f64::NAN] {
            assert!(
                err(SQUARE_PROGRAM, bad, 10.0).contains("must be from"),
                "{bad}"
            );
            assert!(
                err(SQUARE_PROGRAM, 10.0, bad).contains("must be from"),
                "{bad}"
            );
        }
        let big = "G21\nG90\nM4 S0\nF600\nG0 X0 Y0 S0\nG1 X100 Y0 S500\nG1 X100 Y100\nM5\nM2\n";
        assert!(err(big, 1.0, 1.0).contains("more than 400"));
        let nothing = "G21\nG90\nM4 S0\nG0 X0 Y0 S0\nG0 X5 Y5 S0\nM5\nM2\n";
        assert!(err(nothing, 2.0, 2.0).contains("burns nothing"));
        let arc = "G90\nM4 S0\nG0 X0 Y0 S0\nG2 X5 Y5 I1 J1\nM5\nM2\n";
        assert!(err(arc, 2.0, 2.0).contains("is not a word that a program can be split at"));
        assert!(err("G21\nX5 Y5\n", 2.0, 2.0).contains("before G0 or G1"));
        assert!(err("G90\nG0 X0 Y0 S100\n", 2.0, 2.0).contains("rapid move with the laser on"));
        assert!(err("G90\nG0 X1 Z2\n", 2.0, 2.0).contains("Z together with X or Y"));
        assert!(err("G90\nG0 Xone Y2\n", 2.0, 2.0).contains("is not a word of the program"));
    }

    #[test]
    fn random_work_is_burnt_once_in_all_its_length_and_every_zone_passes_the_check() {
        let mut seed = 31u64;
        let mut next = move |m: u64| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) % m
        };
        let mut split = 0;
        for _ in 0..60 {
            let mut program = String::from("G21\nG90\nM4 S0\nF600\n");
            let mut total = 0.0_f64;
            for _ in 0..(1 + next(8)) {
                let (x, y) = (next(41) as f64, next(41) as f64);
                let (x2, y2) = (next(41) as f64, next(41) as f64);
                program.push_str(&format!("G0 X{x} Y{y} S0\nG1 X{x2} Y{y2} S500\n"));
                total += (x2 - x).hypot(y2 - y);
            }
            program.push_str("M5\nM2\n");
            let (w, h) = (7.0 + next(13) as f64, 7.0 + next(13) as f64);
            let zones = match split_program(&program, (0.0, 0.0), w, h) {
                Ok(z) => z,
                Err(e) => {
                    assert!(
                        e.contains("nothing to split") || e.contains("burns nothing"),
                        "{e}"
                    );
                    continue;
                }
            };
            split += 1;
            let burnt: f64 = zones.iter().map(|z| z.burn_mm).sum();
            assert!((burnt - total).abs() < 1e-6, "{burnt} against {total}");
            for z in &zones {
                cut::verify_gcode(&z.gcode, 1000, None).unwrap();
                for word in z.gcode.split_whitespace() {
                    let value = |rest: &str| rest.parse::<f64>().unwrap();
                    if let Some(x) = word.strip_prefix('X') {
                        assert!(
                            (z.at.0 - 1e-6..=z.at.0 + w + 1e-6).contains(&value(x)),
                            "{word} in {}",
                            z.gcode
                        );
                    }
                    if let Some(y) = word.strip_prefix('Y') {
                        assert!(
                            (z.at.1 - 1e-6..=z.at.1 + h + 1e-6).contains(&value(y)),
                            "{word} in {}",
                            z.gcode
                        );
                    }
                }
            }
        }
        assert!(split > 20, "only {split} of the programs were split");
    }
}
