// =============================================================================
// EH3D-PHOENIX-LASER - src/winlive.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - the live adjustment of the power and of the speed, in the window.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! The part of the state of the window for the live adjustment: the layer whose power and speed are adjusted, the two percents that are asked and what the limits of `live` make of them. The
//! default only lowers a value (the range of `[live]` ends at 100 %); a settings file that lets the range go over 100 % lets the adjustment raise a value, and then every raise has to be
//! confirmed once, for the percents that are asked, before it is written, and it never goes over the limits of the machine or of the server. The adjusted values are written into the table of
//! layers (the program is then worked out and sent again): nothing here reaches a job that already runs, because the server has no route for it. All of it is tested without a screen.

use crate::lang::Msg;
use crate::live::{self, Adjusted, Target};
use crate::server;
use crate::vconfig::Settings;
use crate::window::{Key, LayerField, Window};
use crate::winwords::Word;

/// What the window keeps for the live adjustment.
#[derive(Debug, Clone)]
pub struct LivePane {
    /// The row of the table of layers that is adjusted (without a table, the engraving of the picture).
    pub row: usize,
    /// The percents asked, as they are typed.
    pub power_text: String,
    pub speed_text: String,
    /// The percents for which a raise was confirmed (the confirmation is lost when a percent changes).
    confirmed: Option<(String, String)>,
    /// What the last action said.
    pub note: Option<String>,
}

impl Default for LivePane {
    fn default() -> Self {
        LivePane {
            row: 0,
            power_text: "100".to_string(),
            speed_text: "100".to_string(),
            confirmed: None,
            note: None,
        }
    }
}

/// What the limits make of the two percents that were asked.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveView {
    pub power: Result<Adjusted, String>,
    pub speed: Result<Adjusted, String>,
}

impl LiveView {
    /// Whether the adjustment would raise the power or the speed over what the program has.
    pub fn raises(&self) -> bool {
        [&self.power, &self.speed]
            .iter()
            .any(|r| r.as_ref().is_ok_and(Adjusted::raises))
    }

    /// Whether both values are good to be written.
    pub fn is_ok(&self) -> bool {
        self.power.is_ok() && self.speed.is_ok()
    }

    /// Whether the adjustment would make the head slower than the program has it (a slower head burns more).
    pub fn slows(&self) -> bool {
        self.speed
            .as_ref()
            .is_ok_and(|a| a.applied_percent < 100.0 - 1e-9)
    }

    /// Whether sending the adjustment to a job that runs needs a confirmation first: it raises a value or slows the head. A job that runs cannot be taken back by writing a table.
    pub fn needs_confirmation_to_send(&self) -> bool {
        self.raises() || self.slows()
    }
}

/// The whole percents that go to the server for a job that runs: the power is cut down and the speed is cut up, so that a limit is never passed by the cut (the speed is the one that
/// burns more when it goes down).
pub fn whole_percents(power: &Adjusted, speed: &Adjusted) -> (f64, f64) {
    let p = (power.applied_percent + 1e-9).floor();
    let s = (speed.applied_percent - 1e-9).ceil();
    (
        p.clamp(server::ADJUST_FLOOR_PCT, server::ADJUST_CEIL_PCT),
        s.clamp(server::ADJUST_FLOOR_PCT, server::ADJUST_CEIL_PCT),
    )
}

/// A value to be typed in a box: cut down to three decimals (never rounded up, so a limit is never passed by the cut).
pub fn typed(v: f64) -> String {
    format!("{}", (v * 1000.0).floor() / 1000.0)
}

impl Window {
    /// The names of what can be adjusted: the layers of the table, or the engraving of a picture.
    pub fn live_targets(&self) -> Vec<String> {
        if self.rows.is_empty() {
            vec![String::new()]
        } else {
            self.rows.iter().map(|r| r.key.clone()).collect()
        }
    }

    /// Whether the settings let the adjustment go over what the program has.
    pub fn live_may_raise(&self) -> bool {
        self.settings.live.may_raise()
    }

    /// The settings with the limits of the boxes of the window, which are the ones that hold when the program is worked out.
    fn live_settings(&self) -> Result<Settings, String> {
        let mut s = self.settings.clone();
        let (power, speed) = self.limits().map_err(|e| e.text(self.lang))?;
        s.machine.max_power_percent = power;
        s.machine.max_speed_mm_min = speed;
        Ok(s)
    }

    /// The power (a percent of full power) and the speed (mm/min) the program has for what is adjusted.
    pub fn live_programmed(&self) -> Result<(f64, f64), String> {
        if self.rows.is_empty() {
            let number = |key: Key| {
                self.fields
                    .iter()
                    .find(|f| f.key == key)
                    .and_then(|f| f.text.trim().parse::<f64>().ok())
                    .filter(|v| v.is_finite())
            };
            return match (number(Key::Power), number(Key::Feed)) {
                (Some(p), Some(f)) => Ok((p, f)),
                _ => Err(Word::BoxesNotNumbers.tr(self.lang).to_string()),
            };
        }
        let row = self
            .rows
            .get(self.live_pane.row)
            .ok_or_else(|| Word::NoSuchLayer.tr(self.lang).to_string())?;
        let p = self.layer_params(row).map_err(|e| e.text(self.lang))?;
        Ok((p.power_percent, p.speed_mm_min))
    }

    fn live_percent(&self, text: &str, what: Word) -> Result<f64, String> {
        text.trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| what.with(self.lang, &[text.trim()]))
    }

    /// The power and the speed that the limits are worked from when the percents go to a job that runs: they reach every layer of the job, so the highest power and the highest speed of the
    /// layers count, and not those of the layer that is chosen (a layer of 20 % is no reason to let a layer of 45 % go over the limit of the machine).
    /// While a job is followed they are read from the program that was sent: the table may have been changed since, or hold a drawing when what runs is a picture or a text.
    pub fn live_programmed_for_job(&self) -> Result<(f64, f64), String> {
        if let Some((_, text)) = self.server_asked.as_ref().filter(|_| self.server_active()) {
            let limits = crate::verify::Limits {
                s_max: self.settings.machine.s_max,
                ..crate::verify::Limits::default()
            };
            let sent = crate::verify::verify(text.as_bytes(), &limits)?;
            return Ok((sent.max_power_percent, sent.max_feed));
        }
        let (mut power, mut speed) = self.live_programmed()?;
        for row in &self.rows {
            let p = self.layer_params(row).map_err(|e| e.text(self.lang))?;
            power = power.max(p.power_percent);
            speed = speed.max(p.speed_mm_min);
        }
        Ok((power, speed))
    }

    /// What the limits make of the percents that are typed, for the layer that is chosen.
    pub fn live_view(&self) -> Result<LiveView, String> {
        let programmed = self.live_programmed()?;
        self.live_view_from(programmed)
    }

    fn live_view_from(&self, (power, speed): (f64, f64)) -> Result<LiveView, String> {
        let s = self.live_settings()?;
        let pane = &self.live_pane;
        let power = self
            .live_percent(&pane.power_text, Word::PowerPercentNotNumber)
            .and_then(|asked| live::power(&s, Target::Program, power, asked));
        let speed = self
            .live_percent(&pane.speed_text, Word::SpeedPercentNotNumber)
            .and_then(|asked| live::speed(&s, speed, asked));
        Ok(LiveView { power, speed })
    }

    /// Whether the raise of the percents that are typed was confirmed.
    pub fn live_confirmed(&self) -> bool {
        let pane = &self.live_pane;
        pane.confirmed
            .as_ref()
            .is_some_and(|(p, s)| *p == pane.power_text && *s == pane.speed_text)
    }

    /// Confirms the raise for the percents that are typed now. Only a raise that the settings allow can be confirmed.
    pub fn live_confirm(&mut self) -> bool {
        // a slower head burns more: it can be confirmed for a job that runs even when the range of `[live]` ends at 100 %
        let slows = self.live_view().is_ok_and(|v| v.slows());
        if !self.live_may_raise() && !(slows && self.server_active()) {
            self.live_pane.note = Some(Msg::LiveNoRaise.tr(self.lang).to_string());
            return false;
        }
        self.live_pane.confirmed = Some((
            self.live_pane.power_text.clone(),
            self.live_pane.speed_text.clone(),
        ));
        true
    }

    /// Writes the adjusted power and speed into the layer that is chosen (or into the boxes of the engraving). A raise needs the confirmation of the percents that are typed; a value that a
    /// limit held is written as the limit left it. The program is then to be worked out again.
    pub fn live_apply(&mut self) -> bool {
        let view = match self.live_view() {
            Ok(v) => v,
            Err(e) => {
                self.live_pane.note = Some(e);
                return false;
            }
        };
        let (Ok(power), Ok(speed)) = (&view.power, &view.speed) else {
            let why = [&view.power, &view.speed]
                .iter()
                .find_map(|r| r.as_ref().err().cloned())
                .unwrap_or_default();
            self.live_pane.note = Some(why);
            return false;
        };
        if view.raises() && !self.live_confirmed() {
            self.live_pane.note = Some(Msg::LiveRaiseConfirm.tr(self.lang).to_string());
            return false;
        }
        let (power_text, speed_text) = (typed(power.value), typed(speed.value));
        if self.rows.is_empty() {
            for (key, text) in [(Key::Power, power_text), (Key::Feed, speed_text)] {
                if let Some(at) = self.fields.iter().position(|f| f.key == key) {
                    self.set_field(at, text);
                }
            }
        } else {
            let row = self.live_pane.row;
            self.set_layer_field(row, LayerField::Power, power_text);
            self.set_layer_field(row, LayerField::Speed, speed_text);
        }
        self.live_pane.note = None;
        // what was asked is the new 100 %: the program has these values now
        self.live_pane.power_text = "100".to_string();
        self.live_pane.speed_text = "100".to_string();
        self.live_pane.confirmed = None;
        true
    }

    /// The percents for a job this window did not send. Nothing says what power and speed it runs at, so no limit can be worked out for them: only a power at or under what the job was
    /// planned with goes, inside the range of `[live]`, and the speed goes as planned (100 %).
    fn live_percents_of_a_job_not_sent_here(&self) -> Result<(f64, f64), String> {
        let l = &self.settings.live;
        l.validate()?;
        let pane = &self.live_pane;
        let power = self.live_percent(&pane.power_text, Word::PowerPercentNotNumber)?;
        let speed = self.live_percent(&pane.speed_text, Word::SpeedPercentNotNumber)?;
        let lower = power > 0.0 && power <= 100.0 && l.power_min_percent <= 100.0;
        if !lower || (speed - 100.0).abs() > 1e-9 {
            return Err(Word::ProgramNotKnown.tr(self.lang).to_string());
        }
        let power = power.clamp(l.power_min_percent, l.power_max_percent.min(100.0));
        Ok((
            (power + 1e-9)
                .floor()
                .clamp(server::ADJUST_FLOOR_PCT, server::ADJUST_CEIL_PCT),
            100.0,
        ))
    }

    /// Sends the percents that are typed to the job that is followed on the server (`laser/adjust`): they are percents of what the job was planned with, held by the same limits as the
    /// adjustment that is written into the table (the range of `[live]`, the limit of the machine, the limit sent to the server) and then by the bounds that the server gives for the job.
    /// An adjustment that raises a value or slows the head needs the confirmation of those percents first, whatever the settings say about the table. Nothing is written into the table
    /// and nothing is sent without a job that runs on the server; the answer, or why the server did not take it, comes later (`live_answer`). Simulator only: nothing was tried on a laser.
    pub fn live_send(&mut self) -> bool {
        if !self.server_active() {
            self.live_pane.note = Some(Msg::LiveNoJob.tr(self.lang).to_string());
            return false;
        }
        if self.server_job_taken_up {
            return match self.live_percents_of_a_job_not_sent_here() {
                Ok((power_pct, speed_pct)) => self.live_ask(power_pct, speed_pct),
                Err(why) => {
                    self.live_pane.note = Some(why);
                    false
                }
            };
        }
        let view = match self
            .live_programmed_for_job()
            .and_then(|programmed| self.live_view_from(programmed))
        {
            Ok(v) => v,
            Err(e) => {
                self.live_pane.note = Some(e);
                return false;
            }
        };
        let (Ok(power), Ok(speed)) = (&view.power, &view.speed) else {
            let why = [&view.power, &view.speed]
                .iter()
                .find_map(|r| r.as_ref().err().cloned())
                .unwrap_or_default();
            self.live_pane.note = Some(why);
            return false;
        };
        if view.needs_confirmation_to_send() && !self.live_confirmed() {
            self.live_pane.note = Some(Msg::LiveSlowConfirm.tr(self.lang).to_string());
            return false;
        }
        let (power_pct, speed_pct) = whole_percents(power, speed);
        self.live_ask(power_pct, speed_pct)
    }

    /// Asks the server for these percents of the job that is followed.
    fn live_ask(&mut self, power_pct: f64, speed_pct: f64) -> bool {
        let Some(job) = &self.server_job else {
            return false;
        };
        job.0
            .adjust(Some(power_pct), Some(speed_pct), &self.settings);
        self.live_pane.note = Some(
            Word::AdjustAsked.with(self.lang, &[&power_pct.to_string(), &speed_pct.to_string()]),
        );
        true
    }

    /// What the server said of the last adjustment of the job that is followed: the values it put in force, or why it did not take it. `None` while there is no answer.
    pub fn live_answer(&self) -> Option<Result<String, String>> {
        let snap = self.server_job.as_ref()?.0.snapshot();
        Some(match snap.adjusted? {
            Ok(a) => Ok(Word::AdjustPut.with(
                self.lang,
                &[
                    &a.power_pct.to_string(),
                    &a.speed_pct.to_string(),
                    &a.was_power_pct.to_string(),
                    &a.was_speed_pct.to_string(),
                    &a.applied_to,
                ],
            )),
            Err(e) => Err(e),
        })
    }
}
