// =============================================================================
// EH3D-PHOENIX-LASER - src/rotary.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - the rotary: a program for a flat bed judged for a roller or a chuck that turns the work in place of the Y axis.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! A rotary attachment turns a cylinder (a glass, a tumbler, a pen) under the beam: the Y axis of the program becomes the way round the surface, so a move of Y mm is a move of Y mm along the
//! skin of the cylinder, and X stays along its axis. The controller does that when its steps for each millimetre of Y (`$101`) are the steps of one turn of the roller over the
//! circumference of the work (`$101 = steps_per_rev / (pi * diameter)` in a chuck; on rollers the diameter is the one of the driving roller), and the program is the same one as for a flat bed. This module never writes a program and never touches the
//! controller: it plays a program (the `M4` or `M3` one of any command) on a simulated roller and says what the roller would do: how far round it goes, how fast the roller has to turn,
//! the value of `$101` that the work needs and what that is against the one now set. A program that goes round more than one turn would burn over its own start, and a roller that has to turn
//! faster than it can would lose steps (the work would slip out of place with nothing to say so): both are problems. Nothing here was tried on a real rotary: the roller is a simulation.

use crate::preview;

/// The code that starts the error of a rotary that does not pass its check (the command ends with the exit code of a verification that did not pass).
pub const CODE_ROTARY: &str = "PHOENIX-LASER-ROTARY-VERIFY";

/// The smallest and the largest diameter of a work, mm.
pub const DIAMETER_RANGE_MM: (f64, f64) = (1.0, 1000.0);
/// The most steps of one turn of the roller that are taken.
pub const MAX_STEPS_PER_REV: f64 = 10_000_000.0;

/// What the rotary is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rotary {
    /// The diameter of the work at the place that is burnt, mm.
    pub diameter_mm: f64,
    /// The steps of the motor for one turn of the roller (the steps of the motor, the micro-steps and the gears together); when it is not given the value of `$101` is not worked out.
    pub steps_per_rev: Option<f64>,
    /// The `$101` that the controller has now (steps for each millimetre of Y); when it is given the scale against the one that the work needs is said.
    pub y_steps_per_mm: Option<f64>,
    /// The turns of a minute that the roller can make without losing steps; when it is given a program that asks for more is a problem.
    pub max_rpm: Option<f64>,
    /// The diameter of the driving roller, mm, when the work rests on rollers: a turn of the motor then moves the skin of the work by the way round the roller, whatever the work
    /// is. None for a chuck, where the motor turns the work itself.
    pub roller_diameter_mm: Option<f64>,
}

impl Rotary {
    pub fn validate(&self) -> Result<(), String> {
        if !(self.diameter_mm.is_finite()
            && (DIAMETER_RANGE_MM.0..=DIAMETER_RANGE_MM.1).contains(&self.diameter_mm))
        {
            return Err(format!(
                "the diameter is {} mm: it is from {} to {}",
                self.diameter_mm, DIAMETER_RANGE_MM.0, DIAMETER_RANGE_MM.1
            ));
        }
        if let Some(v) = self.steps_per_rev {
            if !(v.is_finite() && (1.0..=MAX_STEPS_PER_REV).contains(&v)) {
                return Err(format!(
                    "the steps of a turn are {v}: they are from 1 to {MAX_STEPS_PER_REV}"
                ));
            }
        }
        if let Some(v) = self.y_steps_per_mm {
            if !(v.is_finite() && (0.001..=100_000.0).contains(&v)) {
                return Err(format!(
                    "the steps for each millimetre of Y are {v}: they are from 0.001 to 100000"
                ));
            }
        }
        if let Some(v) = self.roller_diameter_mm {
            if !(v.is_finite() && (DIAMETER_RANGE_MM.0..=DIAMETER_RANGE_MM.1).contains(&v)) {
                return Err(format!(
                    "the diameter of the roller is {v} mm: it is from {} to {}",
                    DIAMETER_RANGE_MM.0, DIAMETER_RANGE_MM.1
                ));
            }
        }
        if let Some(v) = self.max_rpm {
            if !(v.is_finite() && (0.001..=10_000.0).contains(&v)) {
                return Err(format!(
                    "the most turns a minute are {v}: they are from 0.001 to 10000"
                ));
            }
        }
        Ok(())
    }

    /// The length of one turn of the work, mm.
    pub fn circumference_mm(&self) -> f64 {
        std::f64::consts::PI * self.diameter_mm
    }

    /// The skin that one turn of the motor side moves, mm: the way round the driving roller, or round the work in a chuck.
    pub fn mm_per_turn(&self) -> f64 {
        self.roller_diameter_mm
            .map_or_else(|| self.circumference_mm(), |d| std::f64::consts::PI * d)
    }

    /// The `$101` that the work needs: the steps of a turn over the millimetres of a turn. None when the steps of a turn are not known.
    pub fn required_y_steps_per_mm(&self) -> Option<f64> {
        self.steps_per_rev.map(|n| n / self.mm_per_turn())
    }
}

/// What the simulated roller did with a program.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub circumference_mm: f64,
    /// The lowest and the highest Y the program goes to (every move), mm.
    pub y_range_mm: (f64, f64),
    /// The Y range of the moves that burn, mm; (0, 0) when nothing burns.
    pub burn_y_range_mm: (f64, f64),
    /// How far round the work the burns go, in turns (the Y range of the burns over the circumference).
    pub burn_turns: f64,
    /// The turns that the roller makes in all, counting every move, in both ways.
    pub roller_turns: f64,
    /// The most turns a minute that a move at its own feed asks of the roller.
    pub peak_rpm: f64,
    /// The seconds of the moves that have a feed (the rapid moves have none).
    pub seconds: f64,
    /// The `$101` that the work needs, when the steps of a turn are known.
    pub required_y_steps_per_mm: Option<f64>,
    /// The `$101` that is set over the one that the work needs (1 when they agree), when both are known.
    pub scale: Option<f64>,
    /// What stops the program from being used on the rotary.
    pub problems: Vec<String>,
    pub notes: Vec<String>,
}

impl Report {
    pub fn passes(&self) -> bool {
        self.problems.is_empty()
    }

    /// The report for a program.
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "passes": self.passes(),
            "circumference_mm": self.circumference_mm,
            "y_range_mm": [self.y_range_mm.0, self.y_range_mm.1],
            "burn_y_range_mm": [self.burn_y_range_mm.0, self.burn_y_range_mm.1],
            "burn_turns": self.burn_turns,
            "roller_turns": self.roller_turns,
            "peak_rpm": self.peak_rpm,
            "seconds": self.seconds,
            "required_y_steps_per_mm": self.required_y_steps_per_mm,
            "scale": self.scale,
            "problems": self.problems,
            "notes": self.notes,
        })
    }

    /// The report as lines of text.
    pub fn text(&self) -> String {
        let mut out = format!(
            "circumference {:.3} mm; Y from {:.3} to {:.3} mm; the burns go round {:.3} turns; the roller turns {:.2} times in all and at most {:.2} turns a minute; {:.1} s at feed",
            self.circumference_mm,
            self.y_range_mm.0,
            self.y_range_mm.1,
            self.burn_turns,
            self.roller_turns,
            self.peak_rpm,
            self.seconds
        );
        if let Some(n) = self.required_y_steps_per_mm {
            out.push_str(&format!("\nthe work needs $101 = {n:.4}"));
            if let Some(s) = self.scale {
                out.push_str(&format!(" (the controller now has {:.4} times that)", s));
            }
        }
        for p in &self.problems {
            out.push_str(&format!("\nproblem: {p}"));
        }
        for n in &self.notes {
            out.push_str(&format!("\nnote: {n}"));
        }
        out
    }
}

/// Plays `program` (G-code as the program writes it) on a simulated roller. It fails only for a rotary that cannot be used; what the program does wrong is a problem of the report.
pub fn simulate(program: &str, r: &Rotary) -> Result<Report, String> {
    r.validate()?;
    let read = preview::read(program);
    let c = r.circumference_mm();
    let mut y_range: Option<(f64, f64)> = None;
    let mut burn_range: Option<(f64, f64)> = None;
    let (mut roller_mm, mut seconds, mut peak_mm_min) = (0.0f64, 0.0f64, 0.0f64);
    let mut rapid_roll = false;
    let widen = |range: &mut Option<(f64, f64)>, y: f64| {
        *range = Some(match *range {
            Some((lo, hi)) => (lo.min(y), hi.max(y)),
            None => (y, y),
        });
    };
    for m in &read.moves {
        widen(&mut y_range, m.from.1);
        widen(&mut y_range, m.to.1);
        let dy = (m.to.1 - m.from.1).abs();
        roller_mm += dy;
        if m.power > 0.0 && !m.rapid {
            widen(&mut burn_range, m.from.1);
            widen(&mut burn_range, m.to.1);
        }
        let len = m.length();
        if !m.rapid && m.feed > 0.0 && len > 0.0 {
            seconds += len / (m.feed / 60.0);
            // the roller goes only the part of the move that is along Y
            peak_mm_min = peak_mm_min.max(m.feed * dy / len);
        } else if dy > 0.0 {
            rapid_roll = true;
        }
    }
    let y_range = y_range.unwrap_or((0.0, 0.0));
    let burn_y_range = burn_range.unwrap_or((0.0, 0.0));
    let burn_turns = (burn_y_range.1 - burn_y_range.0) / c;
    let turn = r.mm_per_turn();
    let peak_rpm = peak_mm_min / turn;
    let required = r.required_y_steps_per_mm();
    let scale = required.zip(r.y_steps_per_mm).map(|(need, set)| set / need);
    let mut problems = Vec::new();
    let mut notes = Vec::new();
    if read.moves.is_empty() {
        problems.push("the program has no move to play".to_string());
    }
    for f in &read.faults {
        problems.push(format!("the program itself fails its check: {f}"));
    }
    if burn_turns > 1.0 + 1e-9 {
        problems.push(format!(
            "the burns go round {burn_turns:.3} turns: a program for a rotary goes round at most once (its Y range is at most {c:.3} mm), or its end burns over its start"
        ));
    }
    if let Some(max) = r.max_rpm {
        if peak_rpm > max + 1e-9 {
            problems.push(format!(
                "a move asks the roller for {peak_rpm:.2} turns a minute and it can make {max}: it would lose steps and the work would slip out of place"
            ));
        }
    }
    if let Some(s) = scale {
        if (s - 1.0).abs() > 0.005 {
            problems.push(format!(
                "the $101 of the controller is {s:.4} times the one the work needs: every Y move would be {} than the program says",
                if s > 1.0 { "shorter" } else { "longer" }
            ));
        }
    }
    if required.is_none() {
        notes.push("the steps of a turn are not given (--steps-per-rev), so the $101 that the work needs is not worked out".to_string());
    } else if scale.is_none() {
        notes.push("the $101 that the controller has now is not given (--y-steps), so it is not compared with the one the work needs; read it with `grbl read` first".to_string());
    }
    if rapid_roll {
        notes.push("a rapid move turns the roller: its speed is the one of the controller, which is not known here, and it is not counted in the turns a minute".to_string());
    }
    notes.push("the program is for a flat bed and is not changed: X is along the axis of the work and Y goes round it; the work must be held so that it does not roll or slip, and nothing was tried on a real rotary".to_string());
    Ok(Report {
        circumference_mm: c,
        y_range_mm: y_range,
        burn_y_range_mm: burn_y_range,
        burn_turns,
        roller_turns: roller_mm / turn,
        peak_rpm,
        seconds,
        required_y_steps_per_mm: required,
        scale,
        problems,
        notes,
    })
}

/// A number of a program: four decimals, with no zeros after them.
fn word_number(v: f64) -> String {
    let t = format!("{v:.4}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t == "-0" {
        "0".to_string()
    } else {
        t.to_string()
    }
}

/// The words of a line without its comments.
fn words(line: &str) -> Result<Vec<(char, f64)>, String> {
    let mut code = String::new();
    let mut comment = false;
    for c in line.chars() {
        match c {
            '(' => comment = true,
            ')' => comment = false,
            ';' if !comment => break,
            c if !comment && !c.is_whitespace() => code.push(c.to_ascii_uppercase()),
            _ => {}
        }
    }
    let mut out = Vec::new();
    let mut rest = code.as_str();
    while let Some(letter) = rest.chars().next() {
        if !letter.is_ascii_alphabetic() {
            return Err(format!("'{rest}' is not a word of a program"));
        }
        rest = &rest[1..];
        let end = rest
            .find(|c: char| c.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        let value = rest[..end]
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("{letter}{} is not a number", &rest[..end]))?;
        out.push((letter, value));
        rest = &rest[end..];
    }
    Ok(out)
}

/// The program with its Y moves stretched for the `$101` that the controller has now, so that the roller moves the skin of the work as far as the program says without a change of the
/// controller: every Y is multiplied by the `$101` that the work needs over the one that is set, and the F of each move along both axes is changed so that the skin passes at the
/// same speed. The steps of a turn and the `$101` that is set have to be known. A program with arcs, or with a word that moves or renames places in another way, is refused.
pub fn stretch(program: &str, r: &Rotary) -> Result<String, String> {
    r.validate()?;
    let factor = r
        .required_y_steps_per_mm()
        .zip(r.y_steps_per_mm)
        .map(|(need, set)| need / set)
        .ok_or("a program is stretched for the rotary with --steps-per-rev and --y-steps")?;
    let mut out = format!(
        "(Y stretched by {} for a rotary with $101 = {})\n",
        word_number(factor),
        word_number(r.y_steps_per_mm.unwrap_or(0.0))
    );
    let (mut x, mut y, mut feed, mut motion) = (0.0f64, 0.0f64, 0.0f64, 0i64);
    let mut absolute = true;
    for (i, line) in program.lines().enumerate() {
        let fail = |why: String| format!("line {}: {why}", i + 1);
        let ws = words(line).map_err(fail)?;
        if ws.is_empty() {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        let (mut nx, mut ny, mut nf) = (None, None, None);
        for &(letter, v) in &ws {
            match letter {
                'G' => match (v * 10.0).round() as i64 {
                    0 => motion = 0,
                    10 => motion = 1,
                    900 => absolute = true,
                    910 => absolute = false,
                    40 | 170 | 210 | 540 | 940 => {}
                    _ => {
                        return Err(fail(format!(
                            "G{v} is not taken by the stretch for a rotary (G0, G1, G4, G17, G21, G54, G90, G91 and G94 are)"
                        )))
                    }
                },
                'X' => nx = Some(v),
                'Y' => ny = Some(v),
                'F' => nf = Some(v),
                _ => {}
            }
        }
        if let Some(f) = nf {
            feed = f;
        }
        let (tx, ty) = if absolute {
            (nx.unwrap_or(x), ny.unwrap_or(y))
        } else {
            (x + nx.unwrap_or(0.0), y + ny.unwrap_or(0.0))
        };
        let (old, new) = ((tx - x).hypot(ty - y), (tx - x).hypot((ty - y) * factor));
        let moves = motion == 1 && old > 0.0 && feed > 0.0;
        let mut parts: Vec<String> = Vec::new();
        for &(letter, v) in &ws {
            match letter {
                'Y' => parts.push(format!("Y{}", word_number(v * factor))),
                'F' if moves => {}
                _ => parts.push(format!("{letter}{}", word_number(v))),
            }
        }
        if moves {
            parts.push(format!("F{}", word_number(feed * new / old)));
        }
        out.push_str(&parts.join(" "));
        out.push('\n');
        (x, y) = (tx, ty);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str =
        "G21\nG90\nM4 S0\nF600\nG0 X0 Y0 S0\nG1 X10 Y0 S500\nG1 X10 Y50 S500\nS0\nM5\nM2\n";

    fn rotary(d: f64) -> Rotary {
        Rotary {
            diameter_mm: d,
            steps_per_rev: None,
            y_steps_per_mm: None,
            max_rpm: None,
            roller_diameter_mm: None,
        }
    }

    #[test]
    fn the_circumference_and_the_steps_of_the_work_follow_from_the_diameter() {
        let r = Rotary {
            steps_per_rev: Some(6400.0),
            ..rotary(60.0)
        };
        assert!((r.circumference_mm() - 60.0 * std::f64::consts::PI).abs() < 1e-9);
        let n = r.required_y_steps_per_mm().unwrap();
        assert!((n - 6400.0 / (60.0 * std::f64::consts::PI)).abs() < 1e-9);
        assert_eq!(rotary(60.0).required_y_steps_per_mm(), None);
    }

    #[test]
    fn a_program_that_stays_inside_one_turn_passes_and_its_roller_is_counted() {
        let r = Rotary {
            steps_per_rev: Some(3200.0),
            ..rotary(40.0)
        };
        let rep = simulate(LINE, &r).unwrap();
        assert!(rep.passes(), "{:?}", rep.problems);
        assert!((rep.burn_turns - 50.0 / r.circumference_mm()).abs() < 1e-9);
        assert!((rep.roller_turns - 50.0 / r.circumference_mm()).abs() < 1e-9);
        // 600 mm/min along a 125.66 mm skin is 4.77 turns a minute, all of the move 2 going along Y
        assert!((rep.peak_rpm - 600.0 / r.circumference_mm()).abs() < 1e-6);
        assert!(rep.seconds > 0.0);
        assert!(rep.text().contains("the work needs $101 ="));
    }

    #[test]
    fn a_program_that_goes_round_more_than_once_is_a_problem() {
        // a skin of 31.4 mm and a burn of 50 mm of Y
        let rep = simulate(LINE, &rotary(10.0)).unwrap();
        assert!(!rep.passes());
        assert!(rep
            .problems
            .iter()
            .any(|p| p.contains("goes round at most once")));
        // the same program on a bigger work passes
        assert!(simulate(LINE, &rotary(20.0)).unwrap().passes());
    }

    #[test]
    fn a_roller_that_is_too_slow_for_the_feed_and_a_wrong_scale_are_problems() {
        let slow = Rotary {
            max_rpm: Some(1.0),
            ..rotary(40.0)
        };
        let rep = simulate(LINE, &slow).unwrap();
        assert!(rep.problems.iter().any(|p| p.contains("lose steps")));
        let fast = Rotary {
            max_rpm: Some(60.0),
            ..rotary(40.0)
        };
        assert!(simulate(LINE, &fast).unwrap().passes());
        // $101 of a flat bed (80 steps/mm) against the 3200 steps of a turn over 125.66 mm (25.46 steps/mm)
        let wrong = Rotary {
            steps_per_rev: Some(3200.0),
            y_steps_per_mm: Some(80.0),
            ..rotary(40.0)
        };
        let rep = simulate(LINE, &wrong).unwrap();
        assert!(rep.scale.unwrap() > 3.0);
        assert!(rep.problems.iter().any(|p| p.contains("shorter")));
        let right = Rotary {
            y_steps_per_mm: wrong.required_y_steps_per_mm(),
            ..wrong
        };
        let rep = simulate(LINE, &right).unwrap();
        assert!(rep.passes() && (rep.scale.unwrap() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_move_across_the_axis_does_not_turn_the_roller_and_a_diagonal_turns_it_a_part() {
        let across = "G21\nG90\nM4 S0\nF600\nG0 X0 Y5 S0\nG1 X40 Y5 S500\nS0\nM5\nM2\n";
        let rep = simulate(across, &rotary(40.0)).unwrap();
        assert_eq!(
            (rep.peak_rpm, rep.roller_turns),
            (0.0, 5.0 / rep.circumference_mm)
        );
        assert_eq!(rep.burn_turns, 0.0);
        let diagonal = "G21\nG90\nM4 S0\nF600\nG0 X0 Y0 S0\nG1 X30 Y40 S500\nS0\nM5\nM2\n";
        let rep = simulate(diagonal, &rotary(40.0)).unwrap();
        // 4 fifths of the feed goes along Y
        assert!((rep.peak_rpm - 600.0 * 0.8 / rep.circumference_mm).abs() < 1e-6);
    }

    #[test]
    fn a_rotary_that_cannot_be_used_and_a_program_that_has_no_move_are_told() {
        for bad in [0.5, 1001.0, f64::NAN, f64::INFINITY, -3.0] {
            assert!(simulate(LINE, &rotary(bad)).is_err());
        }
        let bad_steps = Rotary {
            steps_per_rev: Some(0.0),
            ..rotary(40.0)
        };
        assert!(simulate(LINE, &bad_steps).is_err());
        let bad_y = Rotary {
            y_steps_per_mm: Some(f64::NAN),
            ..rotary(40.0)
        };
        assert!(simulate(LINE, &bad_y).is_err());
        let bad_rpm = Rotary {
            max_rpm: Some(-1.0),
            ..rotary(40.0)
        };
        assert!(simulate(LINE, &bad_rpm).is_err());
        let rep = simulate("G21\nM2\n", &rotary(40.0)).unwrap();
        assert!(rep.problems.iter().any(|p| p.contains("no move")));
    }

    #[test]
    fn a_rapid_move_along_y_is_said_and_not_counted_in_the_speed() {
        let p = "G21\nG90\nM4 S0\nF600\nG0 X0 Y0 S0\nG0 X0 Y20 S0\nG1 X10 Y20 S500\nS0\nM5\nM2\n";
        let rep = simulate(p, &rotary(40.0)).unwrap();
        assert_eq!(rep.peak_rpm, 0.0);
        assert!(rep.notes.iter().any(|n| n.contains("rapid move")));
        assert!((rep.roller_turns - 20.0 / rep.circumference_mm).abs() < 1e-9);
    }
}
