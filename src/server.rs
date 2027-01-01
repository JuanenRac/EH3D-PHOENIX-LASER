// =============================================================================
// EH3D-PHOENIX-LASER - src/server.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - the way to the EH3D server.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! The way to the EH3D server: a G-code program is sent to it as a job of its `laser` plugin, the server holds it to the limits of its machine and runs it, and this program follows it, holds it,
//! lets it go on and stops it. The address of the server, the token of this program and the id of the machine are in the settings file (`[server]`), not in the code.
//!
//! The link itself is the one client of the suite (`eh3d-serverclient` of EH3D-COMMON): the same keys with the same ranges, retries with growing pauses (a `POST` is never sent twice), a state of
//! the link, and the refusals of the server by their code in the language of the program. What is this program's own is here: the job, its follower and the check of the program before it leaves.
//!
//! **The stop is an emergency stop.** `POST /api/v1/work/jobs/{id}/cancel` on a job that runs ends it at once and, unless the machine says otherwise, latches the machine: it refuses every job
//! until an administrator releases it ([`Conn::release`]). The program says so when it stops a job, and it never sends a program to a machine that says it is latched.
//!
//! The requests are plain HTTP/1.1, one per connection. The token travels in the clear: use it on a network that can be trusted or through a tunnel. Nothing here has run against a real laser,
//! and the `laser` plugin of the server is a simulator so far.

use crate::cut;
use crate::lang::Lang;
use crate::lasermode::LaserMode;
use crate::linkpane::LoginStore;
use crate::vconfig::{LayerMode, ServerSettings, Settings};
use crate::vector::{Drawing, Pt};
use crate::verify;
use eh3d_serverclient as sc;
use eh3d_serverclient::json::quote;
use eh3d_serverclient::Json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

pub use sc::Link;

/// How often the job is asked how it goes, in milliseconds.
pub const POLL_MS: u64 = 300;
/// How many answers in a row may fail before the job is told as lost (it may still be running on the server, and it is followed on).
pub const LOST_AFTER: u32 = 40;
/// How many turns of `POLL_MS` pass between two readings of a job that is told as lost.
const LOST_WAIT: u32 = 10;
/// How often the thread of the stop looks whether one was asked for, in milliseconds.
const STOP_WATCH_MS: u64 = 10;
/// The longest the first attempt of a stop may take, in seconds (less when `server_timeout_s` is less). Each attempt that fails doubles it, up to `server_timeout_s`.
const STOP_TIMEOUT_S: u64 = 3;
/// The longest one request of a held test fire may take, in seconds.
const FIRE_TIMEOUT_S: u64 = 2;
/// The name this program gives the server when it logs in and when it makes a job: one of the applications the server knows.
pub const APP: &str = "laser";
/// The most lines of a program the laser machine of the server takes.
pub const MAX_LINES: usize = 200_000;
/// The most bytes of a program that are sent.
pub const MAX_SEND_BYTES: usize = 16 << 20;
/// The most points of all the paths of a vector job.
pub const MAX_VECTOR_POINTS: usize = 400_000;
/// The most operations (layers and sub-layers) the server takes in a vector job.
pub const MAX_VECTOR_OPS: usize = 64;
/// The most bytes of the file of a material test that is sent.
pub const MAX_MATERIAL_TEST_BYTES: usize = 4096;
/// The longest test fire this program asks for, in seconds (the machine of the server has a limit of its own, lower).
pub const TEST_FIRE_MAX_S: f64 = 10.0;
/// The shortest test fire, in seconds.
pub const TEST_FIRE_MIN_S: f64 = 0.01;
/// The variable that can hold the token when the settings file does not (a file is easier to leave lying around than the environment of a session).
pub const TOKEN_ENV: &str = "PHOENIX_LASER_SERVER_TOKEN";

/// Where the server is and who this program is on it: the settings of the link, ready to make a connection. The token never shows in a `Debug`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    link: sc::Settings,
    machine: String,
    lang: sc::Lang,
    /// Where the login of the panel of the window is kept, when the connection is to use it.
    login: Option<LoginStore>,
}

/// Whether a machine or a job id can go into a path as it is: letters, digits, `_` and `-`, up to 64.
pub fn safe_segment(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The token of the server by the switch `server_token_keychain` of the settings read from the file at `path` (the keychain of the client of the
/// suite): a token still written in the file is moved into the keychain `vault` and the line `server_token` of the file is left empty; with no
/// token in the file it is read from the keychain; with no keychain, or the switch off, it stays in the file, which only its owner can read. Gives
/// the warning to show, if any. The program passes `eh3d_serverclient::program_vault()`; a test passes a keychain in memory.
pub fn resolve_token(
    s: &mut ServerSettings,
    path: &std::path::Path,
    vault: Option<&dyn sc::Vault>,
) -> Option<String> {
    let loaded = sc::resolve_file_token(
        vault,
        APP,
        path,
        &s.server_address,
        &s.server_token,
        s.server_token_keychain,
    );
    s.server_token = loaded.token.expose().to_string();
    loaded.warning
}

impl Client {
    /// The client for these settings; `None` while the address or the machine is missing, or a value cannot be sent. An empty token is filled from [`TOKEN_ENV`] when it is set.
    pub fn from_settings(s: &ServerSettings, lang: Lang) -> Option<Client> {
        let (a, m) = (s.server_address.trim(), s.server_machine.trim());
        if a.is_empty() || m.is_empty() || !safe_segment(m) {
            return None;
        }
        let token = if s.server_token.trim().is_empty() {
            std::env::var(TOKEN_ENV).unwrap_or_default()
        } else {
            s.server_token.clone()
        };
        Client::with_token(a, &token, m, s, lang)
    }

    fn with_token(
        address: &str,
        token: &str,
        machine: &str,
        s: &ServerSettings,
        lang: Lang,
    ) -> Option<Client> {
        let mut link = sc::Settings::default();
        link.set("server_address", address).ok()?;
        link.set("server_token", token.trim()).ok()?;
        link.set("server_machine", machine).ok()?;
        link.set("server_timeout_s", &s.server_timeout_s.to_string())
            .ok()?;
        link.set("server_retries", &s.server_retries.to_string())
            .ok()?;
        link.set("server_mdns", if s.server_mdns { "on" } else { "off" })
            .ok()?;
        // the key of the station and the keys of the secure link: a value the link refuses keeps its default, as in the panel of the window
        let on = |b: bool| if b { "on" } else { "off" };
        let _ = link.set("server_station_key", s.server_station_key.trim());
        let _ = link.set("server_plain_any_host", on(s.server_plain_any_host));
        let _ = link.set("server_tls_pin", s.server_tls_pin.trim());
        let _ = link.set("server_tls_pinning", on(s.server_tls_pinning));
        Some(Client {
            link,
            machine: machine.to_string(),
            lang: sc::Lang::from_tag(lang.code()).unwrap_or(sc::Lang::En),
            login: None,
        })
    }

    /// The same client keeping its login in this store: a person who logged in through the panel of the window sends the job with that login.
    pub fn with_login(mut self, store: LoginStore) -> Client {
        store.bind(&self.link);
        self.login = Some(store);
        self
    }

    /// Whether a login of the panel is kept for this client.
    pub fn has_login(&self) -> bool {
        self.login.as_ref().is_some_and(LoginStore::is_logged)
    }

    /// The settings of the link, with the token that never shows in a `Debug`.
    pub fn link_settings(&self) -> &sc::Settings {
        &self.link
    }

    /// Whether the link has a token to send: the token of the program or a login of the panel.
    pub fn has_token(&self) -> bool {
        !self.link.server_token.is_empty() || self.has_login()
    }

    /// Whether the token would travel in the clear over a network that is not the person's own.
    pub fn token_in_clear(&self) -> bool {
        self.has_token() && sc::plain_token_warning(&self.link.server_address)
    }

    /// A connection over plain HTTP to the address of the settings.
    pub fn connect(&self) -> Conn {
        self.connect_with(self.link.clone())
    }

    /// The connection of one attempt of a stop, after `failed` attempts that did not arrive: a short wait, one try (the follower sends it again) and more time each time.
    fn connect_for_stop(&self, failed: u32) -> Conn {
        let mut link = self.link.clone();
        link.server_timeout_s = link.server_timeout_s.min(STOP_TIMEOUT_S << failed.min(6));
        link.server_retries = 0;
        self.connect_with(link)
    }

    /// The connection the pulses of a held test fire go over: a short wait and one try, so that nothing is lit long after it was asked for.
    pub(crate) fn connect_for_fire(&self) -> Conn {
        let mut link = self.link.clone();
        link.server_timeout_s = link.server_timeout_s.min(FIRE_TIMEOUT_S);
        link.server_retries = 0;
        self.connect_with(link)
    }

    fn connect_with(&self, link: sc::Settings) -> Conn {
        let mut inner = sc::Client::connect(link);
        if let Some(store) = &self.login {
            inner = inner.with_store(Box::new(store.clone()));
        }
        Conn::over(inner, &self.machine, self.lang)
    }
}

/// What the server says of a job.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JobInfo {
    pub id: String,
    /// `queued`, `running`, `paused`, `done`, `failed` or `cancelled`.
    pub state: String,
    /// The lines done and the lines of the program.
    pub done: u64,
    pub total: u64,
    pub message: String,
}

/// A text for the query of an address: everything but letters, digits and `-_.` as `%XX`.
fn encoded(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.') {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// One result of a material test as the server keeps it. A text has no control characters, so nothing the server says can move the cursor of a terminal; what the server did not give is empty.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MaterialTest {
    pub id: String,
    pub material: String,
    /// `power_speed`, `interval`, `kerf` or `cut`.
    pub kind: String,
    pub thickness_mm: Option<f64>,
    pub power_pct: Option<f64>,
    pub speed_mm_min: Option<f64>,
    pub passes: Option<f64>,
    pub interval_mm: Option<f64>,
    pub kerf_mm: Option<f64>,
    pub machine: String,
    pub note: String,
    /// Who kept it.
    pub by: String,
}

impl MaterialTest {
    /// The test from the JSON the server answers.
    pub fn from_json(v: &Json) -> MaterialTest {
        let word = |k: &str| {
            text_of(v, k)
                .chars()
                .filter(|c| !c.is_control())
                .collect::<String>()
        };
        let number = |k: &str| number_of(v.get(k));
        MaterialTest {
            id: word("id"),
            material: word("material"),
            kind: word("kind"),
            thickness_mm: number("thickness_mm"),
            power_pct: number("power_pct"),
            speed_mm_min: number("speed_mm_min"),
            passes: number("passes"),
            interval_mm: number("interval_mm"),
            kerf_mm: number("kerf_mm"),
            machine: word("machine"),
            note: word("note"),
            by: word("by"),
        }
    }

    /// The test as one line; what is not there is left out.
    pub fn line(&self) -> String {
        let number = |n: Option<f64>| n.map(number_text);
        let mut line = format!("{} {}", self.id, self.material);
        if let Some(t) = number(self.thickness_mm) {
            line.push_str(&format!(" {t} mm"));
        }
        line.push_str(&format!(
            ": {}, {} %, {} mm/min, x{}",
            self.kind,
            number(self.power_pct).unwrap_or_default(),
            number(self.speed_mm_min).unwrap_or_default(),
            number(self.passes).unwrap_or_default()
        ));
        for (value, name) in [(self.interval_mm, "interval"), (self.kerf_mm, "kerf")] {
            if let Some(n) = number(value) {
                line.push_str(&format!(", {name} {n} mm"));
            }
        }
        line
    }
}

fn text_of(v: &Json, key: &str) -> String {
    v.get(key)
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_string()
}

impl JobInfo {
    /// The job from the JSON the server answers.
    pub fn from_json(v: &Json) -> JobInfo {
        JobInfo {
            id: text_of(v, "id"),
            state: text_of(v, "state"),
            done: v.get("done").and_then(Json::as_u64).unwrap_or(0),
            total: v.get("total").and_then(Json::as_u64).unwrap_or(0),
            message: text_of(v, "message"),
        }
    }

    /// The job ended, well or not.
    pub fn finished(&self) -> bool {
        matches!(self.state.as_str(), "done" | "failed" | "cancelled")
    }

    /// The job runs or is held.
    pub fn active(&self) -> bool {
        matches!(self.state.as_str(), "running" | "paused")
    }

    pub fn held(&self) -> bool {
        self.state == "paused"
    }

    pub fn percent(&self) -> u64 {
        // in 128 bits: a server that answers a huge count must not overflow the product
        (u128::from(self.done) * 100)
            .checked_div(u128::from(self.total))
            .map_or(0, |p| p.min(100) as u64)
    }
}

/// The least percent a live adjustment may ask for, and the most (the real-time overrides of a GRBL controller go from 10 to 200 percent; the server holds the same two).
pub const ADJUST_FLOOR_PCT: f64 = 10.0;
pub const ADJUST_CEIL_PCT: f64 = 200.0;

/// Where a live adjustment of the job that runs may go, in whole percents of what the job was planned with, as the server says for that job.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AdjustBounds {
    pub power_min: f64,
    pub power_max: f64,
    pub speed_min: f64,
    pub speed_max: f64,
}

fn number_of(v: Option<&Json>) -> Option<f64> {
    match v {
        Some(Json::Num(n)) if n.is_finite() => Some(*n),
        _ => None,
    }
}

impl AdjustBounds {
    /// The bounds from `{"power_pct": {"min", "max"}, "speed_pct": {"min", "max"}}`; `None` when any of the four is missing.
    pub fn from_json(v: &Json) -> Option<AdjustBounds> {
        let pick = |k: &str, m: &str| number_of(v.get(k).and_then(|o| o.get(m)));
        Some(AdjustBounds {
            power_min: pick("power_pct", "min")?,
            power_max: pick("power_pct", "max")?,
            speed_min: pick("speed_pct", "min")?,
            speed_max: pick("speed_pct", "max")?,
        })
    }
}

/// What the machine says of the live adjustment (`detail.live_adjust`): whether the server takes it, the job it would reach and the bounds for that job.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LiveAdjust {
    /// `laser_live_adjust` is on in the settings of the server (off by default).
    pub enabled: bool,
    /// The job that runs or is held, when there is one.
    pub job: Option<String>,
    pub bounds: Option<AdjustBounds>,
}

/// What the server says of the machine: its state and whether an emergency stop holds it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MachineInfo {
    pub id: String,
    pub name: String,
    /// `idle` or `busy`.
    pub state: String,
    /// An emergency stop latched the machine: no job is taken until an administrator releases it.
    pub latched: bool,
    pub beam_on: bool,
    /// The server takes tabs and a perforation in a vector job (`laser_vector_bridges` of its settings).
    pub vector_bridges: bool,
    /// The server takes a kerf in a cut and a hatch in an engraving of a vector job (`laser_vector_shape` of its settings).
    pub vector_shape: bool,
    /// The live adjustment as the machine says it; `None` when the machine says nothing of it, which is a server older than the adjustment (and older than the `laser_mode` the vector job
    /// sends, which the same releases take).
    pub live_adjust: Option<LiveAdjust>,
    /// Whether the jobs of the machine go to its real controller (`Some(true)`) or are simulated (`Some(false)`); `None` when the server does not say.
    pub to_controller: Option<bool>,
}

impl MachineInfo {
    pub fn from_json(v: &Json) -> MachineInfo {
        let detail = v.get("detail");
        let flag = |k: &str| {
            detail
                .and_then(|d| d.get(k))
                .and_then(Json::as_bool)
                .unwrap_or(false)
        };
        MachineInfo {
            id: text_of(v, "id"),
            name: text_of(v, "name"),
            state: text_of(v, "state"),
            latched: flag("estop_latched"),
            beam_on: flag("beam_on"),
            vector_bridges: flag("vector_bridges"),
            vector_shape: flag("vector_shape"),
            live_adjust: detail
                .and_then(|d| d.get("live_adjust"))
                .map(|l| LiveAdjust {
                    enabled: l.get("enabled").and_then(Json::as_bool).unwrap_or(false),
                    job: l.get("job").and_then(Json::as_str).map(str::to_string),
                    bounds: l.get("bounds").and_then(AdjustBounds::from_json),
                }),
            to_controller: detail
                .and_then(|d| d.get("grbl_jobs"))
                .and_then(|g| g.get("to_controller"))
                .and_then(Json::as_bool),
        }
    }
}

/// The request that makes a G-code job on a machine of the `laser` plugin. The comments of the program are cleaned of what the controller could obey.
pub fn job_request(machine: &str, name: &str, gcode: &str) -> String {
    format!(
        "{{\"machine\":{},\"name\":{},\"app\":{},\"request\":{{\"kind\":\"gcode\",\"text\":{}}}}}",
        quote(machine),
        quote(name),
        quote(APP),
        quote(&crate::preview::clean_comments(gcode))
    )
}

/// One path of a vector job: the layer it belongs to, its points in millimetres of the machine and whether it closes on itself.
#[derive(Debug, Clone, PartialEq)]
pub struct VectorPath {
    pub layer: String,
    pub points: Vec<Pt>,
    pub closed: bool,
}

/// The bridges a cut leaves whole, as the laser plugin takes them in an operation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bridges {
    pub tabs: u32,
    pub tab_width_mm: f64,
    pub perf_cut_mm: f64,
    pub perf_gap_mm: f64,
}

impl Bridges {
    /// The members they add to the operation: the tabs, or the perforation.
    fn members(&self) -> String {
        if self.tabs > 0 {
            format!(
                ",\"tabs\":{},\"tab_width_mm\":{}",
                self.tabs,
                number_text(self.tab_width_mm)
            )
        } else {
            format!(
                ",\"perf_cut_mm\":{},\"perf_gap_mm\":{}",
                number_text(self.perf_cut_mm),
                number_text(self.perf_gap_mm)
            )
        }
    }
}

/// The kerf of a cut or the hatch of an engraving, as the laser plugin takes them in an operation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    Kerf {
        mm: f64,
        /// `auto`, `inside` or `outside`.
        side: &'static str,
    },
    Hatch {
        spacing_mm: f64,
        angle_deg: f64,
        cross: bool,
        overscan_mm: f64,
    },
}

impl Shape {
    /// What the settings of one operation ask of the shape of the work.
    fn of(p: &crate::vconfig::LayerParams, overscan_mm: f64) -> Option<Shape> {
        match p.mode {
            LayerMode::Cut if p.kerf_mm > 0.0 && p.kerf_side != crate::vconfig::KerfSide::None => {
                Some(Shape::Kerf {
                    mm: p.kerf_mm,
                    side: p.kerf_side.word(),
                })
            }
            LayerMode::Engrave if p.hatch_spacing_mm > 0.0 => Some(Shape::Hatch {
                spacing_mm: p.hatch_spacing_mm,
                angle_deg: p.hatch_angle_deg,
                cross: p.hatch_cross,
                overscan_mm,
            }),
            _ => None,
        }
    }

    /// The members they add to the operation.
    fn members(&self) -> String {
        match *self {
            Shape::Kerf { mm, side } => {
                format!(
                    ",\"kerf_mm\":{},\"kerf_side\":{}",
                    number_text(mm),
                    quote(side)
                )
            }
            Shape::Hatch {
                spacing_mm,
                angle_deg,
                cross,
                overscan_mm,
            } => format!(
                ",\"hatch_spacing_mm\":{},\"hatch_angle_deg\":{},\"hatch_cross\":{cross},\"overscan_mm\":{}",
                number_text(spacing_mm),
                number_text(angle_deg),
                number_text(overscan_mm)
            ),
        }
    }
}

/// Whether a layer of the job, or one of its sub-layers, is a cut that asks for tabs or a perforation: then the server is asked whether it takes them.
pub fn asks_bridges(job: &VectorJob, s: &Settings) -> bool {
    job.ops.iter().any(|o| {
        crate::sublayers::operations_of(s, &o.layer)
            .iter()
            .any(|w| {
                w.params.mode == LayerMode::Cut && (w.params.tabs > 0 || w.params.perf_cut_mm > 0.0)
            })
    })
}

/// Whether a layer of the job, or one of its sub-layers, asks for a kerf or a hatch: then the server is asked whether it takes them.
pub fn asks_shape(job: &VectorJob, s: &Settings) -> bool {
    job.ops.iter().any(|o| {
        crate::sublayers::operations_of(s, &o.layer)
            .iter()
            .any(|w| Shape::of(&w.params, s.machine.overscan_mm).is_some())
    })
}

/// What the machine does with the paths of a layer.
#[derive(Debug, Clone, PartialEq)]
pub struct VectorOp {
    /// The tabs or the perforation of a cut, only for a server that says it takes them.
    pub bridges: Option<Bridges>,
    /// The kerf of a cut or the hatch of an engraving, only for a server that says it takes them.
    pub shape: Option<Shape>,
    pub layer: String,
    /// `cut` or `engrave`.
    pub mode: &'static str,
    pub power_pct: f64,
    pub speed_mm_min: f64,
    pub passes: u32,
}

/// A drawing as the `vector` request of the laser plugin takes it: paths and, for each layer, an operation.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VectorJob {
    pub paths: Vec<VectorPath>,
    pub ops: Vec<VectorOp>,
    /// How the laser is to be turned on (`laser_mode` of the settings).
    pub laser_mode: LaserMode,
}

impl VectorJob {
    /// The points of all the paths.
    pub fn points(&self) -> usize {
        self.paths.iter().map(|p| p.points.len()).sum()
    }
}

/// The paths and the operations of a drawing, from the layers of the settings (a layer that is skipped is left out); each sub-layer is one more operation on its layer. The kerf and the hatch of a
/// layer are not sent (nor the tabs: see [`vector_job_with`]): the plugin of the server makes its own program from the shapes, so a note says so for each operation that asked for one. A drawing
/// with nothing to cut or engrave, a point that is not a number, too many points or too many operations are errors.
pub fn vector_job(drawing: &Drawing, s: &Settings) -> Result<(VectorJob, Vec<String>), String> {
    vector_job_with(drawing, s, false, false)
}

/// [`vector_job`] for a server: with `bridges` (the server says it takes them) the tabs or the perforation of each cut go with its operation.
pub fn vector_job_for(
    drawing: &Drawing,
    s: &Settings,
    bridges: bool,
) -> Result<(VectorJob, Vec<String>), String> {
    vector_job_with(drawing, s, bridges, false)
}

/// [`vector_job`] for a server that says what it takes: `bridges` as in [`vector_job_for`], and with `shape` the kerf of each cut and the hatch of each engraving go with its operation too.
pub fn vector_job_with(
    drawing: &Drawing,
    s: &Settings,
    bridges: bool,
    shape: bool,
) -> Result<(VectorJob, Vec<String>), String> {
    s.validate()?;
    let mut job = VectorJob {
        laser_mode: s.machine.laser_mode,
        ..VectorJob::default()
    };
    let mut notes = Vec::new();
    let mut layers: Vec<String> = Vec::new();
    let (placed, own) = cut::placed_paths_with_own(drawing, s)?;
    let own_of = |layer: &str| own.iter().find(|(n, _)| n == layer).map(|(_, p)| *p);
    for (layer, points, closed) in placed {
        if points.len() < 2 {
            continue;
        }
        if points.iter().any(|p| !p.0.is_finite() || !p.1.is_finite()) {
            return Err(format!("layer {layer}: a point is not a number"));
        }
        if job.points() + points.len() > MAX_VECTOR_POINTS {
            return Err(format!(
                "the drawing has more than {MAX_VECTOR_POINTS} points: it is not sent"
            ));
        }
        if !layers.contains(&layer) {
            let params = own_of(&layer).unwrap_or_else(|| s.params_for(&layer));
            if params.mode == LayerMode::Skip {
                continue;
            }
            layers.push(layer.clone());
        }
        job.paths.push(VectorPath {
            layer,
            points,
            closed,
        });
    }
    if job.paths.is_empty() {
        return Err(
            "there is nothing to cut or engrave: every layer is skipped or the drawing is empty"
                .to_string(),
        );
    }
    // the operations in the order the program of this tool works them: engraving first, then the order of the layers
    let mut work: Vec<(usize, crate::sublayers::Operation)> = layers
        .iter()
        .flat_map(|layer| {
            // an object with settings of its own is one operation, as in the program that `vector` writes
            match own_of(layer) {
                Some(params) => vec![crate::sublayers::Operation {
                    layer: layer.clone(),
                    label: String::new(),
                    params,
                }],
                None => crate::sublayers::operations_of(s, layer),
            }
            .into_iter()
            .enumerate()
        })
        .collect();
    work.sort_by(|(sa, a), (sb, b)| {
        crate::sublayers::order_key(&a.params, &a.layer, *sa)
            .cmp(&crate::sublayers::order_key(&b.params, &b.layer, *sb))
    });
    if work.len() > MAX_VECTOR_OPS {
        return Err(format!(
            "the drawing has more than {MAX_VECTOR_OPS} layers and sub-layers: it is not sent"
        ));
    }
    for (_, op) in work {
        let p = op.params;
        let mode = match p.mode {
            LayerMode::Cut => "cut",
            LayerMode::Engrave => "engrave",
            LayerMode::Skip => continue,
        };
        let name = cut::comment_text(&op.name());
        let cut = mode == "cut";
        let asked = cut && (p.tabs > 0 || p.perf_cut_mm > 0.0);
        if bridges && asked && p.tabs > 0 && p.perf_cut_mm > 0.0 {
            return Err(format!(
                "layer {name}: the server takes tabs or a perforation in a cut, not both: nothing is sent"
            ));
        }
        let tabs_lost = !bridges && p.tabs > 0;
        let shape_lost =
            !shape && (p.kerf_mm != 0.0 || (mode == "engrave" && p.hatch_spacing_mm > 0.0));
        if shape_lost || (!shape && tabs_lost) {
            notes.push(format!(
                "layer {name}: the server makes its own program from the shapes, so the kerf, the tabs and the hatch of the layer are not applied (write the program with `phoenix-laser vector` and send that program to apply them){}",
                if bridges { "; the server does take the tabs of a cut" } else { "" }
            ));
        } else if tabs_lost {
            notes.push(format!(
                "layer {name}: the server makes its own program from the shapes, so the tabs of the layer are not applied (write the program with `phoenix-laser vector` and send that program to apply them)"
            ));
        }
        if !bridges && cut && p.perf_cut_mm > 0.0 {
            notes.push(format!(
                "layer {name}: the server makes its own program from the shapes, so the perforation of the layer is not applied and the line is cut whole"
            ));
        }
        job.ops.push(VectorOp {
            bridges: (bridges && asked).then_some(Bridges {
                tabs: p.tabs,
                tab_width_mm: p.tab_width_mm,
                perf_cut_mm: p.perf_cut_mm,
                perf_gap_mm: p.perf_gap_mm,
            }),
            shape: shape
                .then(|| Shape::of(&p, s.machine.overscan_mm))
                .flatten(),
            layer: op.layer,
            mode,
            power_pct: p.power_percent,
            speed_mm_min: p.speed_mm_min,
            passes: p.passes,
        });
    }
    Ok((job, notes))
}

/// The warning about `laser_mode` that a vector job needs, when it needs one. The server takes `laser_mode` of the job (`m4` or `m3`) since the same releases that answer for the adjustment
/// of a job that runs, so a machine that says anything of it (`detail.live_adjust`) needs no warning; a machine that says nothing of it is a server older than that, which would write its
/// program with M4 whatever the job asks, and a job that asks for `m3` is told so, because constant power is the one that burns through.
pub fn laser_mode_note(job: &VectorJob, machine: &MachineInfo) -> Option<String> {
    (job.laser_mode == LaserMode::Constant && machine.live_adjust.is_none()).then(|| {
        "laser_mode = m3 is sent with the job, but this server says nothing of it: an older server ignores it and writes its program with M4 (update the server before burning with M3)".to_string()
    })
}

/// The most power that leaves for the server: the limit of the machine of the settings and the limit of what is sent (`[send]`), the lower of the two.
pub fn send_power_cap(s: &Settings) -> f64 {
    s.machine.max_power_percent.min(s.send.max_power_percent)
}

/// Why a cap is the one it is: the limit of what is sent when it is the lower, and the limit of the machine otherwise.
fn cap_name(s: &Settings) -> String {
    if s.send.max_power_percent < s.machine.max_power_percent {
        format!(
            "the limit of what is sent to the server, {} % (max_power_percent of [send])",
            s.send.max_power_percent
        )
    } else {
        format!(
            "the limit of the machine, {} %",
            s.machine.max_power_percent
        )
    }
}

/// How far (mm, in x and in y) the work of a path of a layer goes past its points, from what the operations ask the server to add: half the kerf outwards and the run-up of a hatch.
fn added_by_the_server(job: &VectorJob, layer: &str, closed: bool) -> (f64, f64) {
    job.ops
        .iter()
        .filter(|o| closed && o.layer == layer)
        .filter_map(|o| o.shape)
        .fold((0.0_f64, 0.0_f64), |(x, y), shape| match shape {
            Shape::Kerf { mm, side } if side != "inside" => (x.max(mm / 2.0), y.max(mm / 2.0)),
            Shape::Kerf { .. } => (x, y),
            Shape::Hatch {
                angle_deg,
                cross,
                overscan_mm,
                ..
            } => {
                let (sin, cos) = angle_deg.to_radians().sin_cos();
                let (mut along_x, mut along_y) = (cos.abs(), sin.abs());
                if cross {
                    let widest = along_x.max(along_y);
                    (along_x, along_y) = (widest, widest);
                }
                (x.max(overscan_mm * along_x), y.max(overscan_mm * along_y))
            }
        })
}

/// What a vector job is checked against before it leaves, as a program is: the limit of power and of speed of the machine of the settings and the bed. A job that does not pass is not sent.
pub fn check_vector_before_send(job: &VectorJob, s: &Settings) -> Result<(), String> {
    let m = &s.machine;
    let mut problems: Vec<String> = Vec::new();
    for o in &job.ops {
        if !o.power_pct.is_finite() || o.power_pct < 0.0 {
            problems.push(format!(
                "layer {} has a power that is not a number from 0 up: {}",
                cut::comment_text(&o.layer),
                o.power_pct
            ));
        }
        if !o.speed_mm_min.is_finite() || o.speed_mm_min <= 0.0 {
            problems.push(format!(
                "layer {} has a speed that is not a number above 0: {}",
                cut::comment_text(&o.layer),
                o.speed_mm_min
            ));
        }
        if o.power_pct > send_power_cap(s) {
            problems.push(format!(
                "layer {} asks for {} % and {} is lower",
                cut::comment_text(&o.layer),
                o.power_pct,
                cap_name(s)
            ));
        }
        if o.speed_mm_min > m.max_speed_mm_min {
            problems.push(format!(
                "layer {} asks for {} mm/min and the limit of the machine is {} mm/min",
                cut::comment_text(&o.layer),
                o.speed_mm_min,
                m.max_speed_mm_min
            ));
        }
    }
    let not_numbers = job
        .paths
        .iter()
        .flat_map(|p| p.points.iter())
        .filter(|q| !q.0.is_finite() || !q.1.is_finite())
        .count();
    if not_numbers > 0 {
        problems.push(format!("{not_numbers} points are not numbers"));
    }
    if let Some((bx, by)) = m.bed_mm {
        let outside = job
            .paths
            .iter()
            .flat_map(|p| p.points.iter())
            .filter(|q| q.0 < 0.0 || q.1 < 0.0 || q.0 > bx || q.1 > by)
            .count();
        if outside > 0 {
            problems.push(format!(
                "{outside} points are outside of the bed ({bx} x {by} mm)"
            ));
        } else {
            // what the server adds to the shapes (the kerf, the run-up of a hatch) has to fit on the bed too
            let past = job
                .paths
                .iter()
                .flat_map(|p| {
                    let (mx, my) = added_by_the_server(job, &p.layer, p.closed);
                    p.points.iter().map(move |q| (*q, mx, my))
                })
                .filter(|(q, mx, my)| {
                    q.0 - mx < 0.0 || q.1 - my < 0.0 || q.0 + mx > bx || q.1 + my > by
                })
                .count();
            if past > 0 {
                problems.push(format!(
                    "{past} points go outside of the bed ({bx} x {by} mm) once the kerf and the run-up that the server adds are counted"
                ));
            }
        }
    }
    if job.points() > MAX_VECTOR_POINTS {
        problems.push(format!("more than {MAX_VECTOR_POINTS} points"));
    }
    problems.extend(crate::guard::path_problems(
        job.paths
            .iter()
            .map(|p| (p.layer.as_str(), p.points.as_slice(), p.closed)),
        &s.zones,
    ));
    // the kerf and the run-up that the server adds have to stay out of the forbidden zones too
    for z in &s.zones {
        let reached = job.paths.iter().find(|p| {
            let (mx, my) = added_by_the_server(job, &p.layer, p.closed);
            let mut wider = z.clone();
            wider.margin_mm += mx.max(my);
            wider.hits_path(&p.points, p.closed) && !z.hits_path(&p.points, p.closed)
        });
        if let Some(p) = reached {
            problems.push(format!(
                "the layer {} reaches the forbidden zone {} once the kerf and the run-up that the server adds are counted",
                cut::comment_text(&p.layer),
                z.describe()
            ));
        }
    }
    problems.extend(s.interlocks.problems());
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "the drawing does not pass the check and is not sent: {}",
            problems.join("; ")
        ))
    }
}

/// A number as JSON writes it: the shortest text that reads back as the same number, with no exponent.
fn number_text(v: f64) -> String {
    format!("{v}")
}

/// The request that makes a `vector` job on a machine of the `laser` plugin.
pub fn vector_request(machine: &str, name: &str, job: &VectorJob) -> String {
    let paths: Vec<String> = job
        .paths
        .iter()
        .map(|p| {
            let points: Vec<String> = p
                .points
                .iter()
                .map(|q| format!("[{},{}]", number_text(q.0), number_text(q.1)))
                .collect();
            format!(
                "{{\"layer\":{},\"points\":[{}],\"closed\":{}}}",
                quote(&p.layer),
                points.join(","),
                p.closed
            )
        })
        .collect();
    let ops: Vec<String> = job
        .ops
        .iter()
        .map(|o| {
            format!(
                "{{\"layer\":{},\"mode\":{},\"power_pct\":{},\"speed\":{},\"passes\":{}{}{}}}",
                quote(&o.layer),
                quote(o.mode),
                number_text(o.power_pct),
                number_text(o.speed_mm_min),
                o.passes,
                o.bridges.map(|b| b.members()).unwrap_or_default(),
                o.shape.map(|s| s.members()).unwrap_or_default()
            )
        })
        .collect();
    format!(
        "{{\"machine\":{},\"name\":{},\"app\":{},\"request\":{{\"kind\":\"vector\",\"laser_mode\":{},\"paths\":[{}],\"operations\":[{}]}}}}",
        quote(machine),
        quote(name),
        quote(APP),
        quote(job.laser_mode.word()),
        paths.join(","),
        ops.join(",")
    )
}

/// What a test fire is checked against before it leaves: a power that is more than 0 and up to the limit of the machine of the settings, and a time from [`TEST_FIRE_MIN_S`] to
/// [`TEST_FIRE_MAX_S`] seconds. The server holds the fire to the limits of its own machine as well (a lower one, by default).
pub fn check_test_fire(power_pct: f64, seconds: f64, s: &Settings) -> Result<(), String> {
    if !power_pct.is_finite() || power_pct <= 0.0 || power_pct > 100.0 {
        return Err("the power of a test fire is a number above 0 and up to 100 percent".into());
    }
    if power_pct > send_power_cap(s) {
        return Err(format!(
            "{power_pct} % is over {} of the settings: nothing is fired",
            cap_name(s)
        ));
    }
    if !seconds.is_finite() || !(TEST_FIRE_MIN_S..=TEST_FIRE_MAX_S).contains(&seconds) {
        return Err(format!(
            "the time of a test fire is a number from {TEST_FIRE_MIN_S} to {TEST_FIRE_MAX_S} seconds"
        ));
    }
    let stopped = s.interlocks.problems();
    if !stopped.is_empty() {
        return Err(format!("nothing is fired: {}", stopped.join("; ")));
    }
    Ok(())
}

/// The body of the request that fires the laser for a moment (`laser/test-fire`).
pub fn test_fire_request(power_pct: f64, seconds: f64) -> String {
    format!(
        "{{\"power_pct\":{},\"seconds\":{}}}",
        number_text(power_pct),
        number_text(seconds)
    )
}

/// What the server says of a test fire.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FireInfo {
    pub fired: bool,
    pub power_pct: f64,
    pub seconds: f64,
}

impl FireInfo {
    pub fn from_json(v: &Json) -> FireInfo {
        let num = |k: &str| match v.get(k) {
            Some(Json::Num(n)) if n.is_finite() => *n,
            _ => 0.0,
        };
        FireInfo {
            fired: v.get("fired").and_then(Json::as_bool).unwrap_or(false),
            power_pct: num("power_pct"),
            seconds: num("seconds"),
        }
    }
}

/// What an adjustment of a job that runs is checked against before it leaves, with no server asked: at least one of the two values, each a whole percent from [`ADJUST_FLOOR_PCT`] to
/// [`ADJUST_CEIL_PCT`] and inside the range of `[live]` of the settings (which only lowers the power and only lowers the speed unless the file says otherwise). The server holds the job to
/// its own bounds as well, and the machine of the settings is held by the window before it asks (see `Window::live_send`).
pub fn check_adjust(power: Option<f64>, speed: Option<f64>, s: &Settings) -> Result<(), String> {
    if power.is_none() && speed.is_none() {
        return Err("an adjustment has a power, a speed or both".into());
    }
    let l = &s.live;
    for (name, v, lo, hi) in [
        ("power", power, l.power_min_percent, l.power_max_percent),
        ("speed", speed, l.speed_min_percent, l.speed_max_percent),
    ] {
        let Some(v) = v else { continue };
        if !v.is_finite() || v.fract() != 0.0 {
            return Err(format!(
                "the {name} of an adjustment is a whole number of percent of what the job was planned with"
            ));
        }
        if !(ADJUST_FLOOR_PCT..=ADJUST_CEIL_PCT).contains(&v) {
            return Err(format!(
                "the {name} of an adjustment is from {ADJUST_FLOOR_PCT} to {ADJUST_CEIL_PCT} percent: to stop a job use the pause or the emergency stop"
            ));
        }
        if !(lo..=hi).contains(&v) {
            return Err(format!(
                "the {name} of {v} percent is outside the range of [live] of the settings ({lo} to {hi} percent)"
            ));
        }
    }
    Ok(())
}

/// The body of the request that adjusts the job that runs (`laser/adjust`): whole percents of what the job was planned with, one of them or both.
pub fn adjust_request(power: Option<f64>, speed: Option<f64>) -> String {
    let mut members = Vec::new();
    if let Some(p) = power {
        members.push(format!("\"power_pct\":{}", number_text(p)));
    }
    if let Some(s) = speed {
        members.push(format!("\"speed_pct\":{}", number_text(s)));
    }
    format!("{{{}}}", members.join(","))
}

/// What the server says of an adjustment it did: the values in force, the ones before and where it was applied.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AdjustInfo {
    pub job: String,
    pub power_pct: f64,
    pub speed_pct: f64,
    pub was_power_pct: f64,
    pub was_speed_pct: f64,
    /// `simulator` or the controller the change went to.
    pub applied_to: String,
}

impl AdjustInfo {
    pub fn from_json(v: &Json) -> AdjustInfo {
        let num = |o: Option<&Json>, k: &str| number_of(o.and_then(|o| o.get(k))).unwrap_or(0.0);
        AdjustInfo {
            job: text_of(v, "job"),
            power_pct: num(Some(v), "power_pct"),
            speed_pct: num(Some(v), "speed_pct"),
            was_power_pct: num(v.get("was"), "power_pct"),
            was_speed_pct: num(v.get("was"), "speed_pct"),
            applied_to: text_of(v, "applied_to"),
        }
    }
}

/// Says why a value is past the bounds the server gave for the job, or `None` when it is inside them.
fn past_bounds(power: Option<f64>, speed: Option<f64>, b: &AdjustBounds) -> Option<String> {
    for (name, v, lo, hi) in [
        ("power", power, b.power_min, b.power_max),
        ("speed", speed, b.speed_min, b.speed_max),
    ] {
        let Some(v) = v else { continue };
        if v > hi {
            return Some(format!(
                "the {name} of {v} percent is over the most the server allows for this job ({hi} percent of what it was planned with)"
            ));
        }
        if v < lo {
            return Some(format!(
                "the {name} of {v} percent is under the least the server allows for this job ({lo} percent of what it was planned with)"
            ));
        }
    }
    None
}

/// What the server and the machine say about taking an adjustment now, before one is sent. `Err` is the reason it would not be taken.
pub fn adjust_allowed(
    machine: &MachineInfo,
    power: Option<f64>,
    speed: Option<f64>,
) -> Result<(), String> {
    if machine.latched {
        return Err(
            "an emergency stop holds the machine: an administrator has to release it before anything is adjusted".into(),
        );
    }
    let Some(live) = &machine.live_adjust else {
        return Err(
            "this server does not take the adjustment of a job that runs (it is older than the adjustment)".into(),
        );
    };
    if !live.enabled {
        return Err(
            "the adjustment of a job that runs is off in the server: set laser_live_adjust = true in server.cfg".into(),
        );
    }
    if live.job.is_none() {
        return Err("no job runs or is held on the machine: there is nothing to adjust".into());
    }
    match &live.bounds {
        Some(b) => past_bounds(power, speed, b).map_or(Ok(()), Err),
        None => Err("the server gave no bounds for the job: nothing is adjusted".into()),
    }
}

/// The code of a job whose machine has its head elsewhere than where the job was analysed from.
const POSITION_CHANGED: &str = "laser_position_changed";

/// The sentence of that code, used while the catalog of the suite this program is built with does not have it.
fn position_changed_words(lang: sc::Lang) -> &'static str {
    match lang {
        sc::Lang::En => "The laser head is not where it was when the job was analysed. Nothing was sent; prepare the job again.",
        sc::Lang::Es => "El cabezal del láser no está donde estaba al analizar el trabajo. No se ha enviado nada; vuelve a preparar el trabajo.",
        sc::Lang::It => "La testa laser non è dove si trovava quando il lavoro è stato analizzato. Non è stato inviato nulla; prepara di nuovo il lavoro.",
        sc::Lang::De => "Der Laserkopf ist nicht dort, wo er bei der Analyse des Auftrags war. Es wurde nichts gesendet; bereiten Sie den Auftrag erneut vor.",
        sc::Lang::Fr => "La tête laser n'est pas là où elle était lors de l'analyse de la tâche. Rien n'a été envoyé ; préparez à nouveau la tâche.",
        sc::Lang::Pt => "A cabeça do laser não está onde estava quando o trabalho foi analisado. Nada foi enviado; prepare o trabalho novamente.",
        sc::Lang::Zh => "激光头不在分析作业时的位置。没有发送任何内容；请重新准备作业。",
        sc::Lang::Ja => "レーザーヘッドがジョブを解析したときの位置にありません。何も送信していません。ジョブをもう一度準備してください。",
    }
}

/// The message of a job of the server as it is shown. A head found elsewhere just before the job was sent is told by its code at the start of the message: that one is said in the
/// language of the person, followed by what the server says of the places. Any other message is shown as it comes.
pub fn job_message(message: &str, lang: sc::Lang) -> String {
    match message
        .strip_prefix(POSITION_CHANGED)
        .and_then(|rest| rest.strip_prefix(':'))
    {
        Some(detail) => error_message(
            &sc::ClientError::Server {
                status: 409,
                code: Some(POSITION_CHANGED.to_string()),
                detail: detail.trim().to_string(),
            },
            lang,
        ),
        None => message.to_string(),
    }
}

/// What a refusal or a failure says to the person, in their language: the text of the code of the server, followed by the detail the server gave when the text does not already hold it.
pub fn error_message(e: &sc::ClientError, lang: sc::Lang) -> String {
    let text = match e {
        sc::ClientError::Server {
            code: Some(code),
            detail,
            ..
        } if code == POSITION_CHANGED && sc::lookup(code).is_none() => {
            let words = position_changed_words(lang);
            return if detail.is_empty() {
                words.to_string()
            } else {
                format!("{words}: {detail}")
            };
        }
        _ => e.text(lang),
    };
    match e {
        sc::ClientError::Server { detail, .. } if !detail.is_empty() && !text.contains(detail) => {
            format!("{text}: {detail}")
        }
        _ => text,
    }
}

/// A failure of a call: what to tell the person, and whether the cure is a new login (the token is gone or was refused).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub text: String,
    pub needs_login: bool,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

impl Failure {
    /// The server does no pulse outside a job on this machine: it asks for the test fire as a job.
    pub fn wants_test_fire_job(&self) -> bool {
        self.text.contains("\"kind\": \"test_fire\"")
    }

    fn plain(text: &str) -> Failure {
        Failure {
            text: text.to_string(),
            needs_login: false,
        }
    }
}

/// The state of the link in a word for the log.
pub fn link_word(link: Link) -> &'static str {
    match link {
        Link::Unknown => "not tried yet",
        Link::Connected => "connected",
        Link::Disconnected => "disconnected",
        Link::LoggedOut => "logged out",
    }
}

fn checked_id(id: &str) -> Result<&str, Failure> {
    if safe_segment(id) {
        Ok(id)
    } else {
        Err(Failure::plain(
            "the id of the job has characters that cannot go into a request",
        ))
    }
}

/// What the program is checked against before it leaves: the limits of the machine of the settings (the full power, the limits of power and speed, the bed) as `phoenix-laser verify` checks
/// them. A program that does not pass is not sent, whatever the server would say; the problems are told in one text. A program of more than [`MAX_LINES`] lines or [`MAX_SEND_BYTES`] bytes is
/// refused too, because the machine of the server takes no more.
pub fn check_before_send(gcode: &str, s: &Settings) -> Result<(), String> {
    check_program(gcode, s, false)
}

/// As [`check_before_send`], for a macro of the person: a macro that only waits or works the air does not move the head, and that is not held against it.
pub fn check_macro_before_send(gcode: &str, s: &Settings) -> Result<(), String> {
    check_program(gcode, s, true)
}

fn check_program(gcode: &str, s: &Settings, may_stand_still: bool) -> Result<(), String> {
    if gcode.len() > MAX_SEND_BYTES {
        return Err(format!(
            "the program is larger than {MAX_SEND_BYTES} bytes: it is not sent"
        ));
    }
    let lines = gcode.lines().count();
    if lines > MAX_LINES {
        return Err(format!(
            "the program has {lines} lines and the laser machine of the server takes {MAX_LINES} at the most: it is not sent"
        ));
    }
    let m = &s.machine;
    let limits = verify::Limits {
        s_max: m.s_max,
        max_power_percent: send_power_cap(s),
        max_speed_mm_min: m.max_speed_mm_min,
        bed_mm: m.bed_mm,
        accel_mm_s2: 1000.0,
        rapid_mm_min: m.rapid_mm_min,
        overscan_mm: s.verify.overscan_mm,
        arc_tolerance_mm: s.verify.arc_tolerance_mm,
    };
    let verdict = verify::verify_with(gcode.as_bytes(), &limits, &verify::guard_of(s))?;
    let mut problems = verdict.problems.clone();
    if may_stand_still {
        problems.retain(|p| p != verify::NO_MOVE);
    }
    if problems.is_empty() {
        Ok(())
    } else {
        let hint = if send_power_cap(s) < m.max_power_percent {
            format!(" (power is held to {})", cap_name(s))
        } else {
            String::new()
        };
        Err(format!(
            "the program does not pass the check and is not sent: {}{hint}",
            problems.join("; ")
        ))
    }
}

/// One connection to the server: the client of the suite, the machine and the language the refusals are told in.
pub struct Conn {
    inner: sc::Client,
    machine: String,
    lang: sc::Lang,
    /// The hash of the job that the person authorised, if they did.
    approved: Option<String>,
    /// The hash of the job the last send did not start because the server asks for an authorization of it.
    asked: Option<String>,
    /// For the job of a test fire: the button that has to be held still when the job is started.
    held: Option<Arc<crate::testfire::Deadman>>,
}

impl Conn {
    /// A connection over a client already made (a server in memory for the tests, a tunnel).
    pub fn over(inner: sc::Client, machine: &str, lang: sc::Lang) -> Conn {
        Conn {
            inner,
            machine: machine.to_string(),
            lang,
            approved: None,
            asked: None,
            held: None,
        }
    }

    /// The jobs sent from now on are started only while this button is held.
    pub(crate) fn start_only_while(&mut self, held: Arc<crate::testfire::Deadman>) {
        self.held = Some(held);
    }

    /// The person was shown the job with this hash and authorised it: the next send authorises and starts that job and no other.
    pub fn approve(&mut self, hash: &str) {
        self.approved = Some(hash.to_string());
    }

    /// The hash of the job the last send left unstarted for want of an authorization.
    pub fn asked_authorization(&self) -> Option<&str> {
        self.asked.as_deref()
    }

    /// The state of the link.
    pub fn link(&self) -> Link {
        self.inner.link()
    }

    /// The message of a job, in the language of this connection (`job_message`).
    pub fn job_words(&self, message: &str) -> String {
        job_message(message, self.lang)
    }

    fn fail(&self, e: &sc::ClientError) -> Failure {
        Failure {
            text: error_message(e, self.lang),
            needs_login: e.needs_login(),
        }
    }

    /// `GET /health` (no login needed): whether the server is there.
    pub fn health(&mut self) -> Result<sc::Health, Failure> {
        self.inner.health().map_err(|e| self.fail(&e))
    }

    /// One request to a route that needs the login: the JSON of the answer (`Json::Null` when it is not JSON).
    fn json(&mut self, method: &str, path: &str, body: Option<&str>) -> Result<Json, Failure> {
        match self.inner.request(method, path, body) {
            Ok(reply) => Ok(Json::parse(&reply.body).unwrap_or(Json::Null)),
            Err(e) => Err(self.fail(&e)),
        }
    }

    fn machine_path(&self) -> Result<String, Failure> {
        if safe_segment(&self.machine) {
            Ok(format!("/api/v1/work/machines/{}", self.machine))
        } else {
            Err(Failure::plain(
                "the id of the machine has characters that cannot go into a request",
            ))
        }
    }

    /// The machine of the server: its state and whether an emergency stop holds it.
    pub fn machine(&mut self) -> Result<MachineInfo, Failure> {
        let path = self.machine_path()?;
        Ok(MachineInfo::from_json(&self.json("GET", &path, None)?))
    }

    /// Makes the job on the machine and starts it; the answer is the job. A machine that an emergency stop holds is not sent a program (it would refuse it), and a job that the server kept but
    /// could not start is not left lying ready on it.
    pub fn send(&mut self, name: &str, gcode: &str) -> Result<JobInfo, Failure> {
        let body = job_request(&self.machine, name, gcode);
        self.send_body(&body)
    }

    /// As `send`, with a drawing as a `vector` job: the plugin of the server makes the program from the paths and holds it to the same limits as any other.
    pub fn send_vector(&mut self, name: &str, job: &VectorJob) -> Result<JobInfo, Failure> {
        let body = vector_request(&self.machine, name, job);
        self.send_body(&body)
    }

    fn send_body(&mut self, body: &str) -> Result<JobInfo, Failure> {
        let machine = self.machine()?;
        if machine.latched {
            return Err(Failure::plain(
                "an emergency stop holds the machine: an administrator has to release it before a program is sent",
            ));
        }
        let made = self.json("POST", "/api/v1/work/jobs", Some(body))?;
        let id = made
            .get("id")
            .and_then(Json::as_str)
            .ok_or_else(|| Failure::plain("the server did not give the job an id"))?;
        let id = checked_id(id)?.to_string();
        self.asked = None;
        let hash = made
            .get("toolpath_sha256")
            .and_then(Json::as_str)
            .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(str::to_string);
        let mut wanted = false;
        let started = match self.approved.clone() {
            Some(approved) if hash.as_deref() != Some(approved.as_str()) => Err(Failure::plain(
                "the job the server made is not the one you authorised: nothing was started, send it again to see what it asks",
            )),
            approved => approved
                .map_or(Ok(()), |h| {
                    self.json(
                        "POST",
                        &format!("/api/v1/work/jobs/{id}/authorize"),
                        Some(&format!("{{\"toolpath_sha256\":\"{h}\"}}")),
                    )
                    .map(|_| ())
                })
                .and_then(|()| {
                    if self.held.as_ref().is_some_and(|h| !h.held()) {
                        return Err(Failure::plain(crate::testfire::NOT_STARTED));
                    }
                    let path = format!("/api/v1/work/jobs/{id}/start");
                    match self.inner.request("POST", &path, None) {
                        Ok(reply) => Ok(Json::parse(&reply.body).unwrap_or(Json::Null)),
                        Err(e) => {
                            wanted = e.code() == Some("authorization_required");
                            Err(self.fail(&e))
                        }
                    }
                }),
        };
        match started {
            Ok(v) => Ok(JobInfo::from_json(&v)),
            Err(why) => {
                if wanted {
                    self.asked = hash;
                }
                // the answer may be all that was lost: the job is known to be over only when the server says so
                let over = |v: Result<Json, Failure>| {
                    v.ok().is_some_and(|v| JobInfo::from_json(&v).finished())
                };
                let cancel = self.json("POST", &format!("/api/v1/work/jobs/{id}/cancel"), None);
                if over(cancel) || over(self.json("GET", &format!("/api/v1/work/jobs/{id}"), None))
                {
                    Err(why)
                } else {
                    Err(Failure {
                        text: format!(
                            "{}. THE JOB {id} MAY BE RUNNING: it could not be confirmed that it was cancelled. Stop it with the physical emergency stop or with `phoenix-laser server stop {id}`",
                            why.text
                        ),
                        needs_login: why.needs_login,
                    })
                }
            }
        }
    }

    /// Fires the laser for a moment at a low power, with no job (`laser/test-fire`: to find the focus). The server refuses it while a job runs, while an emergency stop holds the machine, with the
    /// enclosure open or the air assist off, and above its own limit of a test fire. It is never sent twice.
    pub fn test_fire(&mut self, power_pct: f64, seconds: f64) -> Result<FireInfo, Failure> {
        let path = format!("{}/laser/test-fire", self.machine_path()?);
        let body = test_fire_request(power_pct, seconds);
        Ok(FireInfo::from_json(&self.json(
            "POST",
            &path,
            Some(&body),
        )?))
    }

    /// The test fire of a machine whose jobs go to its real controller: a job of the kind `test_fire`, started like any other, with the authorization of its hash.
    pub fn test_fire_job(&mut self, power_pct: f64, seconds: f64) -> Result<JobInfo, Failure> {
        let body = format!(
            "{{\"machine\":{},\"name\":\"test fire\",\"app\":{},\"request\":{{\"kind\":\"test_fire\",\"power_pct\":{},\"seconds\":{}}}}}",
            quote(&self.machine),
            quote(APP),
            number_text(power_pct),
            number_text(seconds)
        );
        self.send_body(&body)
    }

    /// The emergency stop of the machine, whatever it does and whoever started it (`emergency-stop`, open to any login); the machine stays latched until an administrator releases it.
    pub fn emergency_stop(&mut self) -> Result<HaltAnswer, Failure> {
        let path = format!("{}/emergency-stop", self.machine_path()?);
        let v = self.json("POST", &path, None)?;
        Ok(HaltAnswer {
            outcome: text_of(&v, "outcome"),
            latched: v
                .get("latched")
                .and_then(Json::as_bool)
                .or_else(|| v.get("estop_latched").and_then(Json::as_bool)),
        })
    }

    /// The results of material tests the server keeps, the newest first, one line each; with `material`, only the ones of it.
    pub fn material_tests(&mut self, material: Option<&str>) -> Result<Vec<String>, Failure> {
        let tests = self.material_test_list(material)?;
        Ok(tests.iter().map(MaterialTest::line).collect())
    }

    /// As [`Conn::material_tests`], each test with all its values.
    pub fn material_test_list(
        &mut self,
        material: Option<&str>,
    ) -> Result<Vec<MaterialTest>, Failure> {
        let mut path = "/api/v1/laser/material-tests".to_string();
        if let Some(m) = material {
            path.push_str("?material=");
            path.push_str(&encoded(m));
        }
        let answer = self.json("GET", &path, None)?;
        let tests = answer
            .get("tests")
            .and_then(Json::as_array)
            .ok_or_else(|| Failure::plain("the server did not give a list of material tests"))?;
        Ok(tests.iter().map(MaterialTest::from_json).collect())
    }

    /// Keeps the result of a material test on the server: `body` is its JSON, as `docs/API.md` of the server writes it; the server checks it. The answer is the line of what was kept.
    pub fn add_material_test(&mut self, body: &str) -> Result<String, Failure> {
        if body.len() > MAX_MATERIAL_TEST_BYTES || !matches!(Json::parse(body), Ok(Json::Obj(_))) {
            return Err(Failure::plain(
                "a material test is one JSON object of 4096 bytes at the most",
            ));
        }
        let made = self.json("POST", "/api/v1/laser/material-tests", Some(body))?;
        Ok(MaterialTest::from_json(&made).line())
    }

    /// Changes the power and the speed of the job that runs or is held on the machine (`laser/adjust`), in whole percents of what the job was planned with. Nothing is sent when a value is not
    /// a whole percent or is outside `[live]` of the settings, or when the machine says that it would not take it (the adjustment is off in the server, no job runs, the machine is latched, a
    /// value past the bounds the server gave for the job): the answer is the reason. The server decides again, and what it refuses leaves the job as it was.
    pub fn adjust(
        &mut self,
        power: Option<f64>,
        speed: Option<f64>,
        s: &Settings,
    ) -> Result<AdjustInfo, Failure> {
        check_adjust(power, speed, s).map_err(|e| Failure::plain(&e))?;
        let machine = self.machine()?;
        adjust_allowed(&machine, power, speed).map_err(|e| Failure::plain(&e))?;
        let path = format!("{}/laser/adjust", self.machine_path()?);
        let body = adjust_request(power, speed);
        Ok(AdjustInfo::from_json(&self.json(
            "POST",
            &path,
            Some(&body),
        )?))
    }

    pub fn job(&mut self, id: &str) -> Result<JobInfo, Failure> {
        let id = checked_id(id)?;
        Ok(JobInfo::from_json(&self.json(
            "GET",
            &format!("/api/v1/work/jobs/{id}"),
            None,
        )?))
    }

    /// Holds a job, lets it go on or stops it. The stop is the emergency stop of the machine: it ends the job at once and the machine stays latched until an administrator releases it.
    pub fn order(&mut self, id: &str, what: Order) -> Result<JobInfo, Failure> {
        let id = checked_id(id)?;
        let v = self.json(
            "POST",
            &format!("/api/v1/work/jobs/{id}/{}", what.word()),
            None,
        )?;
        Ok(JobInfo::from_json(&v))
    }

    /// Releases the latch of an emergency stop (the server wants an administrator); the answer says whether a latch was there.
    pub fn release(&mut self) -> Result<bool, Failure> {
        let path = format!("{}/laser/release", self.machine_path()?);
        let v = self.json("POST", &path, None)?;
        Ok(v.get("released").and_then(Json::as_bool).unwrap_or(false))
    }
}

/// What the server answers to the emergency stop of a machine.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HaltAnswer {
    /// `stopped`, `idle`, `asked`, `not_reached`, `refused`, `error` or `no_answer`; empty when the server does not say.
    pub outcome: String,
    /// Whether the machine is left latched.
    pub latched: Option<bool>,
}

impl HaltAnswer {
    /// The order left for the machine, or there was nothing to stop.
    pub fn taken(&self) -> bool {
        matches!(self.outcome.as_str(), "" | "stopped" | "idle" | "asked")
    }
}

/// What is known of a stop of the machine that no followed job stands behind.
#[derive(Debug, Clone, Default)]
pub struct StopState {
    /// The server took the stop.
    pub over: bool,
    pub latched: Option<bool>,
    /// Why the last attempt did not arrive.
    pub error: Option<String>,
}

/// The emergency stop of a machine, whoever started what it does: it has a thread of its own and is sent again until the server takes it.
pub struct MachineStop {
    shared: Arc<Mutex<StopState>>,
    detach: Arc<AtomicBool>,
}

impl MachineStop {
    pub fn start(client: &Client) -> MachineStop {
        let client = client.clone();
        MachineStop::start_over(move |failed| client.connect_for_stop(failed))
    }

    /// As `start`, over connections made by the caller, told how many attempts have failed.
    pub fn start_over(connect: impl Fn(u32) -> Conn + Send + 'static) -> MachineStop {
        let shared = Arc::new(Mutex::new(StopState::default()));
        let detach = Arc::new(AtomicBool::new(false));
        let (s, d) = (shared.clone(), detach.clone());
        thread::spawn(move || {
            let mut failed = 0u32;
            while !d.load(Ordering::SeqCst) {
                let answer = connect(failed).emergency_stop();
                if let Ok(mut state) = s.lock() {
                    match answer {
                        Ok(halt) if halt.taken() => {
                            state.over = true;
                            state.latched = halt.latched;
                            state.error = None;
                            return;
                        }
                        Ok(halt) => state.error = Some(halt.outcome),
                        Err(why) => state.error = Some(why.text),
                    }
                }
                failed = failed.saturating_add(1);
                thread::sleep(Duration::from_millis(POLL_MS));
            }
        });
        MachineStop { shared, detach }
    }

    pub fn snapshot(&self) -> StopState {
        self.shared.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

impl Drop for MachineStop {
    fn drop(&mut self) {
        self.detach.store(true, Ordering::SeqCst);
    }
}

/// One look at the machine, made on a thread of its own so that a screen does not wait for it.
pub struct MachineLook {
    answer: Arc<Mutex<Option<Result<MachineInfo, String>>>>,
}

impl MachineLook {
    pub fn start(client: &Client) -> MachineLook {
        MachineLook::start_over(client.connect())
    }

    /// As `start`, over a connection made by the caller.
    pub fn start_over(mut conn: Conn) -> MachineLook {
        let answer = Arc::new(Mutex::new(None));
        let out = answer.clone();
        thread::spawn(move || {
            let seen = conn.machine().map_err(|why| why.text);
            if let Ok(mut held) = out.lock() {
                *held = Some(seen);
            }
        });
        MachineLook { answer }
    }

    /// `None` while the server has not answered.
    pub fn answer(&self) -> Option<Result<MachineInfo, String>> {
        self.answer.lock().ok().and_then(|a| a.clone())
    }
}

/// What the operator can tell a job on the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Pause,
    Resume,
    /// The emergency stop: the job ends at once and the machine is latched.
    Stop,
}

impl Order {
    fn word(self) -> &'static str {
        match self {
            Order::Pause => "pause",
            Order::Resume => "resume",
            Order::Stop => "cancel",
        }
    }
}

/// What the program shows of a job on the server.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub info: Option<JobInfo>,
    /// Why the program was not taken, or why there is no news of a job that may still be running (a lost server, a login that is gone).
    pub error: Option<String>,
    /// Why the server did not take the last order; the job is followed all the same.
    pub order_error: Option<String>,
    /// A stop was asked and nothing says yet that it arrived: it is sent again and again, and the person has to be told to stop the machine by hand.
    pub stop_unanswered: bool,
    /// The job was not started because the server asks a person to authorise it: the hash of what it will do.
    pub authorize: Option<String>,
    /// The following is over: the job ended or the server did not take the program. A job that is not known to have ended is followed on.
    pub over: bool,
    /// The state of the link after the last call: nothing until the first one.
    pub link: Option<Link>,
    /// The machine is latched by an emergency stop: known after a stop and when the job ends without finishing.
    pub latched: Option<bool>,
    /// What the last adjustment of the job came to: the values the server put in force, or why nothing was adjusted. It does not end the following.
    pub adjusted: Option<Result<AdjustInfo, String>>,
}

/// What the thread that follows a job is told to do.
enum Command {
    Order(Order),
    Adjust {
        power: Option<f64>,
        speed: Option<f64>,
        settings: Box<Settings>,
    },
}

/// Makes the connection of a follower anew. A login that the server refused is forgotten by its connection, which could not send a stop any more; a new one takes the token of the settings,
/// or the login made since in the panel.
type Reconnect = Box<dyn Fn() -> Conn + Send + Sync>;

/// Makes the connection one attempt of a stop goes over, from the number of attempts that already failed.
type StopConnect = Box<dyn Fn(u32) -> Conn + Send>;

/// What a follower begins with: a program to send as a new job, or a job that is on the server already.
enum Task {
    Send { name: String, gcode: String },
    Attach(String),
}

/// A job on the server and the thread that follows it. The stop has a thread and a connection of its own, so that it does not wait for a reading or an order that hangs.
pub struct Follow {
    shared: Arc<Mutex<Snapshot>>,
    orders: Sender<Command>,
    stop: Arc<AtomicBool>,
    detach: Arc<AtomicBool>,
}

impl Follow {
    /// Sends the program as a new job and follows it.
    pub fn start(client: &Client, name: &str, gcode: &str) -> Follow {
        let again = client.clone();
        let stopper = client.clone();
        Follow::spawn_with(
            client.connect(),
            Some(Box::new(move || again.connect())),
            Some(Box::new(move |failed| stopper.connect_for_stop(failed))),
            Task::Send {
                name: name.to_string(),
                gcode: gcode.to_string(),
            },
        )
    }

    /// Follows a job that is on the server already, whoever started it: nothing is sent, and it can be held and stopped like one sent from here.
    pub fn attach(client: &Client, id: &str) -> Follow {
        let again = client.clone();
        let stopper = client.clone();
        Follow::spawn_with(
            client.connect(),
            Some(Box::new(move || again.connect())),
            Some(Box::new(move |failed| stopper.connect_for_stop(failed))),
            Task::Attach(id.to_string()),
        )
    }

    /// As `attach`, over a connection already made (see `start_over`).
    pub fn attach_over(conn: Conn, id: String) -> Follow {
        Follow::spawn_with(conn, None, None, Task::Attach(id))
    }

    /// As `start`, for a job the person authorised: the server is told their authorization of this hash before the start.
    pub fn start_authorized(client: &Client, name: &str, gcode: &str, hash: &str) -> Follow {
        let again = client.clone();
        let stopper = client.clone();
        let mut conn = client.connect();
        conn.approve(hash);
        Follow::spawn_with(
            conn,
            Some(Box::new(move || again.connect())),
            Some(Box::new(move |failed| stopper.connect_for_stop(failed))),
            Task::Send {
                name: name.to_string(),
                gcode: gcode.to_string(),
            },
        )
    }

    /// As `start`, over a connection already made. It is the only one there is: the stop goes over it, after the request that is on the way.
    pub fn start_over(conn: Conn, name: String, gcode: String) -> Follow {
        Follow::spawn_with(conn, None, None, Task::Send { name, gcode })
    }

    /// As `start`, over connections made by the caller, for the tests.
    #[cfg(test)]
    fn spawn(conn: Conn, again: Option<Reconnect>, name: String, gcode: String) -> Follow {
        let again = again.map(Arc::new);
        let stop_over = again
            .clone()
            .map(|a| -> StopConnect { Box::new(move |_| a()) });
        let again = again.map(|a| -> Reconnect { Box::new(move || a()) });
        Follow::spawn_with(conn, again, stop_over, Task::Send { name, gcode })
    }

    fn spawn_with(
        conn: Conn,
        again: Option<Reconnect>,
        stop_over: Option<StopConnect>,
        task: Task,
    ) -> Follow {
        let shared = Arc::new(Mutex::new(Snapshot::default()));
        let (orders, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let detach = Arc::new(AtomicBool::new(false));
        let (s, a, d) = (shared.clone(), stop.clone(), detach.clone());
        thread::spawn(move || follow(conn, again, stop_over, &task, &s, &rx, &a, &d));
        Follow {
            shared,
            orders,
            stop,
            detach,
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        self.shared.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn pause(&self) {
        let _ = self.orders.send(Command::Order(Order::Pause));
    }

    pub fn resume(&self) {
        let _ = self.orders.send(Command::Order(Order::Resume));
    }

    /// The emergency stop of the job on the server (the machine is latched afterwards).
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// The stop of this job, apart from the follower.
    pub fn stopper(&self) -> StopHandle {
        StopHandle {
            stop: self.stop.clone(),
            shared: self.shared.clone(),
        }
    }

    /// A stop was asked for, the server has not taken it yet and the job is not known to have ended.
    pub fn stop_pending(&self) -> bool {
        self.stop.load(Ordering::SeqCst) && !is_over(&self.shared)
    }

    /// Asks the server to change the power and the speed of the job that is followed (percents of what it was planned with). The answer arrives in the snapshot (`adjusted`); the
    /// request is checked against the settings, the machine and the bounds of the server before it is sent, and the job is not stopped by a refusal.
    pub fn adjust(&self, power: Option<f64>, speed: Option<f64>, settings: &Settings) {
        set(&self.shared, |s| s.adjusted = None);
        let _ = self.orders.send(Command::Adjust {
            power,
            speed,
            settings: Box::new(settings.clone()),
        });
    }
}

/// The stop of a followed job, to be asked for from a screen that does not hold the follower.
pub struct StopHandle {
    stop: Arc<AtomicBool>,
    shared: Arc<Mutex<Snapshot>>,
}

impl StopHandle {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// A stop was asked for and nothing says yet that it reached the machine.
    pub fn unanswered(&self) -> bool {
        self.shared
            .lock()
            .is_ok_and(|s| s.stop_unanswered && !s.over)
    }
}

impl Drop for Follow {
    fn drop(&mut self) {
        // the job stays where it is on the server: only the following ends
        self.detach.store(true, Ordering::SeqCst);
    }
}

fn set(shared: &Mutex<Snapshot>, f: impl FnOnce(&mut Snapshot)) {
    if let Ok(mut g) = shared.lock() {
        f(&mut g);
    }
}

/// As `set`, for what a request answered: an answer that arrives after the job is known to have ended changes nothing.
fn set_live(shared: &Mutex<Snapshot>, f: impl FnOnce(&mut Snapshot)) {
    set(shared, |s| {
        if !s.over {
            f(s);
        }
    });
}

fn is_over(shared: &Mutex<Snapshot>) -> bool {
    shared.lock().map(|g| g.over).unwrap_or(false)
}

/// One attempt of the stop that was asked for. A failure is told in the snapshot and gives `Err` with whether the server wants a new login.
fn send_stop(
    conn: &mut Conn,
    id: &str,
    shared: &Mutex<Snapshot>,
    stop: &AtomicBool,
) -> Result<(), bool> {
    match conn.order(id, Order::Stop) {
        Ok(info) => {
            stop.store(false, Ordering::SeqCst);
            // after a stop the machine is asked whether it is latched, so that the person is told
            let latched = conn.machine().map(|m| m.latched).ok();
            let over = info.finished();
            set_live(shared, |s| {
                s.info = Some(info);
                s.link = Some(conn.link());
                s.order_error = None;
                s.stop_unanswered = false;
                s.latched = latched.or(s.latched);
                if over {
                    s.error = None;
                    s.over = true;
                }
            });
            Ok(())
        }
        Err(why) => {
            set_live(shared, |s| {
                s.order_error = Some(why.text);
                s.stop_unanswered = true;
            });
            Err(why.needs_login)
        }
    }
}

/// Waits for a stop to be asked for and sends it, over a new connection at each attempt, until the server takes it or the job is known to have ended.
fn watch_stop(
    connect: StopConnect,
    id: &str,
    shared: &Mutex<Snapshot>,
    stop: &AtomicBool,
    detach: &AtomicBool,
) {
    let mut failed = 0u32;
    while !detach.load(Ordering::SeqCst) && !is_over(shared) {
        if stop.load(Ordering::SeqCst) {
            if send_stop(&mut connect(failed), id, shared, stop).is_ok() {
                failed = 0;
            } else {
                failed = failed.saturating_add(1);
                thread::sleep(Duration::from_millis(POLL_MS));
            }
        }
        thread::sleep(Duration::from_millis(STOP_WATCH_MS));
    }
}

#[allow(clippy::too_many_arguments)]
fn follow(
    mut conn: Conn,
    again: Option<Reconnect>,
    stop_over: Option<StopConnect>,
    task: &Task,
    shared: &Arc<Mutex<Snapshot>>,
    orders: &Receiver<Command>,
    stop: &Arc<AtomicBool>,
    detach: &Arc<AtomicBool>,
) {
    let begun = match task {
        Task::Send { name, gcode } => conn.send(name, gcode),
        Task::Attach(id) => conn.job(id),
    };
    let mut info = match begun {
        Ok(i) => i,
        Err(why) => {
            set(shared, |s| {
                s.error = Some(why.text);
                s.authorize = conn.asked_authorization().map(str::to_string);
                s.link = Some(conn.link());
                s.over = true;
            });
            return;
        }
    };
    let id = info.id.clone();
    let ended = info.finished();
    set(shared, |s| {
        s.info = Some(info.clone());
        s.link = Some(conn.link());
        // a job that was taken up may have ended before the first reading
        s.over = ended && matches!(task, Task::Attach(_));
    });
    // without a connection of its own the stop is sent by this thread
    let stops_here = stop_over.is_none();
    if let Some(connect) = stop_over {
        let (id, s, a, d) = (id.clone(), shared.clone(), stop.clone(), detach.clone());
        thread::spawn(move || watch_stop(connect, &id, &s, &a, &d));
    }
    let mut lost = 0u32;
    // turns to let pass before the next reading of a job the server gives no news of
    let mut wait = 0u32;
    loop {
        if detach.load(Ordering::SeqCst) || is_over(shared) {
            return;
        }
        while let Ok(command) = orders.try_recv() {
            // looked at for each command: the stop may be asked while the one before it is on the way
            let stopping = stop.load(Ordering::SeqCst);
            match command {
                // nothing sets the job going again while its stop is on the way
                Command::Order(Order::Resume) if stopping => {}
                Command::Order(order) => match conn.order(&id, order) {
                    Ok(i) => {
                        info = i;
                        set_live(shared, |s| {
                            s.info = Some(info.clone());
                            s.order_error = None;
                        });
                    }
                    Err(why) => set_live(shared, |s| s.order_error = Some(why.text)),
                },
                Command::Adjust { .. } if stopping => set(shared, |s| {
                    s.adjusted = Some(Err("the job is being stopped".to_string()));
                }),
                Command::Adjust {
                    power,
                    speed,
                    settings,
                } => {
                    let done = conn.adjust(power, speed, &settings).map_err(|why| why.text);
                    set(shared, |s| s.adjusted = Some(done));
                }
            }
        }
        if stops_here && stop.load(Ordering::SeqCst) {
            if let (Err(true), Some(again)) = (send_stop(&mut conn, &id, shared, stop), &again) {
                conn = again();
            }
            if is_over(shared) {
                return;
            }
        }
        if wait > 0 {
            wait -= 1;
        } else {
            match conn.job(&id) {
                Ok(i) => {
                    lost = 0;
                    info = i;
                    let over = info.finished();
                    let latched = (over && info.state != "done")
                        .then(|| conn.machine().map(|m| m.latched).ok())
                        .flatten();
                    set_live(shared, |s| {
                        s.info = Some(info.clone());
                        s.link = Some(conn.link());
                        s.error = None;
                        s.over = over;
                        if over {
                            s.order_error = None;
                            s.stop_unanswered = false;
                        }
                        if latched.is_some() {
                            s.latched = latched;
                        }
                    });
                    if over {
                        return;
                    }
                }
                Err(why) => {
                    lost = lost.saturating_add(1);
                    // no news is not an end: the job may still be running, so it is followed on (more slowly) and can still be stopped
                    if why.needs_login || lost >= LOST_AFTER {
                        wait = LOST_WAIT;
                        set_live(shared, |s| {
                            s.error = Some(if why.needs_login {
                                why.text.clone()
                            } else {
                                format!(
                                    "lost the server ({}); the job may still be running on it",
                                    why.text
                                )
                            });
                        });
                    }
                    set_live(shared, |s| s.link = Some(conn.link()));
                    if let (true, Some(again)) = (why.needs_login, &again) {
                        conn = again();
                    }
                }
            }
        }
        thread::sleep(Duration::from_millis(POLL_MS));
    }
}

/// A stand-in for the `laser` plugin of the server, in memory, for the tests of this program and of the programs that use it: it checks the token, holds a program as a job, runs it in two
/// readings, holds it, stops it with the latch of an emergency stop and lets only an administrator release the latch. It is a double, not the server.
pub mod sim {
    use super::{quote, Json};
    use eh3d_serverclient as sc;
    use std::sync::{Arc, Mutex};

    struct SimJob {
        id: String,
        state: &'static str,
        done: u64,
        total: u64,
        /// A job of the kind `test_fire`: the percent of power and the seconds.
        fire: Option<(f64, f64)>,
        /// The start waits for the authorization of the hash.
        locked: bool,
    }

    struct State {
        operator: String,
        admin: String,
        machine: String,
        latched: bool,
        bridges: bool,
        shape: bool,
        /// The material tests that were kept, the newest first.
        tests: Vec<String>,
        /// `None`: a server that says nothing of the adjustment; `Some(on)`: whether `laser_live_adjust` is on.
        live: Option<bool>,
        /// The power and the speed in force for the job that runs, in percent of what it was planned with.
        pct: (f64, f64),
        /// The most power and the least speed the server allows (`laser_live_adjust_power_max_pct` and `laser_live_adjust_speed_min_pct`).
        live_power_max: f64,
        live_speed_min: f64,
        next: u32,
        jobs: Vec<SimJob>,
        slow: bool,
        seen: Vec<String>,
        bodies: Vec<String>,
        fires: Vec<(f64, f64)>,
        /// `Some`: the machine says whether its jobs go to a real controller.
        to_controller: Option<bool>,
        /// The next test fires are answered as not done.
        misfires: bool,
        /// The jobs go to the real controller: each has a hash that has to be authorised, and a test fire is a job.
        authorizes: bool,
    }

    /// The hash the stand-in gives every job of a machine that asks for an authorization.
    pub const JOB_HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    /// The server in memory. Clones share the same state, so a test keeps one to look at and gives the other to the client.
    #[derive(Clone)]
    pub struct LaserSim(Arc<Mutex<State>>);

    fn answer(status: u16, body: String) -> (u16, String) {
        (status, body)
    }

    fn refusal(status: u16, code: &str, detail: &str) -> (u16, String) {
        answer(
            status,
            format!("{{\"error\":{},\"detail\":{}}}", quote(code), quote(detail)),
        )
    }

    fn job_json(machine: &str, j: &SimJob) -> String {
        format!(
            "{{\"id\":{},\"machine\":{},\"plugin\":\"laser\",\"state\":\"{}\",\"done\":{},\"total\":{},\"message\":\"\"}}",
            quote(&j.id),
            quote(machine),
            j.state,
            j.done,
            j.total
        )
    }

    impl LaserSim {
        /// A server with one machine, `laser-1`, a token for an operator and a token for an administrator.
        pub fn new(operator_token: &str, admin_token: &str) -> LaserSim {
            LaserSim(Arc::new(Mutex::new(State {
                operator: operator_token.to_string(),
                admin: admin_token.to_string(),
                machine: "laser-1".to_string(),
                latched: false,
                bridges: false,
                shape: false,
                tests: Vec::new(),
                live: Some(false),
                pct: (100.0, 100.0),
                live_power_max: 100.0,
                live_speed_min: 100.0,
                next: 1,
                jobs: Vec::new(),
                seen: Vec::new(),
                slow: false,
                bodies: Vec::new(),
                fires: Vec::new(),
                misfires: false,
                authorizes: false,
                to_controller: None,
            })))
        }

        fn state(&self) -> std::sync::MutexGuard<'_, State> {
            self.0.lock().unwrap_or_else(|p| p.into_inner())
        }

        /// Makes a running job go one step at each reading instead of half of its way, so that it lasts while something else is asked of it.
        pub fn slow_jobs(&self) {
            self.state().slow = true;
        }

        /// The requests the server saw, as `METHOD path`.
        pub fn seen(&self) -> Vec<String> {
            self.state().seen.clone()
        }

        /// The bodies of the requests the server saw.
        pub fn bodies(&self) -> Vec<String> {
            self.state().bodies.clone()
        }

        /// The test fires the server did, as (percent of power, seconds).
        pub fn fires(&self) -> Vec<(f64, f64)> {
            self.state().fires.clone()
        }

        /// Makes the machine one whose jobs go to its real controller: a job has a hash and starts only after it is authorised, and a test fire is taken only as a job.
        pub fn ask_authorizations(&self) {
            let mut st = self.state();
            st.authorizes = true;
            st.to_controller = Some(true);
        }

        /// Makes the server answer a test fire as one it did not do.
        pub fn misfire(&self) {
            self.state().misfires = true;
        }

        /// Whether an emergency stop holds the machine.
        pub fn latched(&self) -> bool {
            self.state().latched
        }

        /// Latches the machine, as an emergency stop of another client would.
        pub fn latch(&self) {
            self.state().latched = true;
        }

        /// Says in the detail of the machine that it takes tabs and a perforation.
        pub fn take_bridges(&self) {
            self.state().bridges = true;
        }

        /// Says in the detail of the machine that it takes a kerf and a hatch.
        pub fn take_shape(&self) {
            self.state().shape = true;
        }

        /// Makes the machine say whether its jobs go to a real controller.
        pub fn jobs_go_to_controller(&self, real: bool) {
            self.state().to_controller = Some(real);
        }

        /// Turns the adjustment of a job that runs on, with the most power and the least speed the server allows (its defaults are 100 and 100).
        pub fn allow_adjust(&self, power_max: f64, speed_min: f64) {
            let mut st = self.state();
            st.live = Some(true);
            st.live_power_max = power_max;
            st.live_speed_min = speed_min;
        }

        /// Makes the server one that says nothing of the adjustment, as one older than it does.
        pub fn old_server(&self) {
            self.state().live = None;
        }

        /// The power and the speed in force for the job, in percent of what it was planned with.
        pub fn adjusted(&self) -> (f64, f64) {
            self.state().pct
        }

        /// The answer to a request: the status and the body.
        pub fn handle(
            &self,
            method: &str,
            path: &str,
            token: Option<&str>,
            body: Option<&str>,
        ) -> (u16, String) {
            let mut st = self.state();
            st.seen.push(format!("{method} {path}"));
            st.bodies.push(body.unwrap_or_default().to_string());
            if (method, path) == ("GET", "/api/v1/health") {
                return answer(
                    200,
                    "{\"name\":\"eh3d-server\",\"version\":\"sim\",\"api_revision\":1,\"status\":\"ok\"}"
                        .to_string(),
                );
            }
            let is_admin = token == Some(st.admin.as_str());
            if !is_admin && token != Some(st.operator.as_str()) {
                return refusal(401, "unauthorized", "");
            }
            let machine = st.machine.clone();
            let own = format!("/api/v1/work/machines/{machine}");
            if method == "GET" && path == own {
                let busy = st
                    .jobs
                    .iter()
                    .any(|j| matches!(j.state, "running" | "paused"));
                let live = match st.live {
                    None => String::new(),
                    Some(on) => {
                        let job = st
                            .jobs
                            .iter()
                            .find(|j| matches!(j.state, "running" | "paused"))
                            .map_or("null".to_string(), |j| quote(&j.id));
                        let bounds = if busy {
                            format!(
                                "{{\"power_pct\":{{\"min\":10,\"max\":{}}},\"speed_pct\":{{\"min\":{},\"max\":200}}}}",
                                st.live_power_max, st.live_speed_min
                            )
                        } else {
                            "null".to_string()
                        };
                        format!(",\"live_adjust\":{{\"enabled\":{on},\"job\":{job},\"bounds\":{bounds}}}")
                    }
                };
                let real = st.to_controller.map_or(String::new(), |real| {
                    format!(",\"grbl_jobs\":{{\"to_controller\":{real}}}")
                });
                return answer(
                    200,
                    format!(
                        "{{\"id\":{},\"name\":\"Laser\",\"plugin\":\"laser\",\"state\":\"{}\",\"detail\":{{\"estop_latched\":{},\"beam_on\":false,\"vector_bridges\":{},\"vector_shape\":{}{live}{real}}}}}",
                        quote(&machine),
                        if busy { "busy" } else { "idle" },
                        st.latched,
                        st.bridges,
                        st.shape
                    ),
                );
            }
            if method == "POST" && path == "/api/v1/laser/material-tests" {
                let Some(rest) = body.and_then(|b| b.trim().strip_prefix('{')) else {
                    return refusal(400, "bad_request", "the body is not JSON");
                };
                let kept = format!("{{\"id\":\"rc-{}\",{rest}", st.tests.len() + 1);
                st.tests.insert(0, kept.clone());
                return answer(201, kept);
            }
            if method == "GET" && path.starts_with("/api/v1/laser/material-tests") {
                return answer(200, format!("{{\"tests\":[{}]}}", st.tests.join(",")));
            }
            if method == "POST" && path == format!("{own}/laser/adjust") {
                if st.live != Some(true) {
                    return refusal(409, "laser_adjust_off", "laser_live_adjust is not on");
                }
                if st.latched {
                    return refusal(409, "laser_estop_latched", "the machine is latched");
                }
                let Some(request) = body.and_then(|b| Json::parse(b).ok()) else {
                    return refusal(400, "bad_request", "the body is not JSON");
                };
                let ask = |k: &str| match request.get(k) {
                    Some(Json::Num(n)) => Some(*n),
                    _ => None,
                };
                let (power, speed) = (ask("power_pct"), ask("speed_pct"));
                if power.is_none() && speed.is_none() {
                    return refusal(
                        422,
                        "bad_plugin_request",
                        "an adjustment has power_pct, speed_pct or both",
                    );
                }
                if !st
                    .jobs
                    .iter()
                    .any(|j| matches!(j.state, "running" | "paused"))
                {
                    return refusal(409, "not_in_state", "no job runs or is held");
                }
                let was = st.pct;
                let (p, s) = (power.unwrap_or(was.0), speed.unwrap_or(was.1));
                if p > st.live_power_max || !(10.0..=200.0).contains(&s) || s < st.live_speed_min {
                    return refusal(422, "laser_adjust_limit", "past the bounds of this job");
                }
                st.pct = (p, s);
                return answer(
                    200,
                    format!(
                        "{{\"job\":\"w-1\",\"power_pct\":{p},\"speed_pct\":{s},\"was\":{{\"power_pct\":{},\"speed_pct\":{}}},\"applied_to\":\"simulator\"}}",
                        was.0, was.1
                    ),
                );
            }
            if method == "POST" && path == format!("{own}/emergency-stop") {
                let mut was_busy = false;
                for job in st.jobs.iter_mut() {
                    if matches!(job.state, "queued" | "running" | "paused") {
                        was_busy |= job.state != "queued";
                        job.state = "cancelled";
                    }
                }
                st.latched = true;
                let outcome = if was_busy { "stopped" } else { "idle" };
                return answer(
                    200,
                    format!("{{\"ok\":true,\"outcome\":\"{outcome}\",\"latched\":true}}"),
                );
            }
            if method == "POST" && path == format!("{own}/laser/release") {
                if !is_admin {
                    return refusal(403, "forbidden", "");
                }
                let was = st.latched;
                st.latched = false;
                return answer(
                    200,
                    format!("{{\"released\":{was},\"estop_latched\":false}}"),
                );
            }
            if method == "POST" && path == format!("{own}/laser/test-fire") {
                let number = |k: &str| match body.and_then(|b| Json::parse(b).ok()) {
                    Some(v) => match v.get(k) {
                        Some(Json::Num(n)) => Some(*n),
                        _ => None,
                    },
                    None => None,
                };
                if st.latched {
                    return refusal(409, "laser_estop_latched", "the machine is latched");
                }
                if st.authorizes {
                    return refusal(
                        422,
                        "bad_plugin_request",
                        "a test fire goes as a job ({\"kind\": \"test_fire\"})",
                    );
                }
                if st
                    .jobs
                    .iter()
                    .any(|j| matches!(j.state, "running" | "paused"))
                {
                    return refusal(409, "machine_busy", "a job runs");
                }
                let (Some(pct), seconds) = (number("power_pct"), number("seconds").unwrap_or(0.05))
                else {
                    return refusal(422, "bad_plugin_request", "power_pct is a number");
                };
                if !(pct > 0.0 && pct <= 100.0) || !(0.01..=1.0).contains(&seconds) {
                    return refusal(422, "bad_plugin_request", "out of range");
                }
                if pct > 1.0 {
                    return refusal(
                        422,
                        "test_fire_refused",
                        "a test fire may use 1 percent at the most (test_fire_max_pct)",
                    );
                }
                if st.misfires {
                    return answer(
                        200,
                        format!("{{\"fired\":false,\"power_pct\":{pct},\"seconds\":{seconds}}}"),
                    );
                }
                st.fires.push((pct, seconds));
                return answer(
                    200,
                    format!("{{\"fired\":true,\"power_pct\":{pct},\"seconds\":{seconds}}}"),
                );
            }
            if method == "POST" && path == "/api/v1/work/jobs" {
                let Some(request) = body.and_then(|b| Json::parse(b).ok()) else {
                    return refusal(400, "bad_request", "the body is not JSON");
                };
                if request.get("machine").and_then(Json::as_str) != Some(machine.as_str()) {
                    return refusal(404, "unknown_machine", "");
                }
                if st.latched {
                    return refusal(409, "laser_estop_latched", "the machine is latched");
                }
                let inner = request.get("request");
                let kind = inner.and_then(|r| r.get("kind")).and_then(Json::as_str);
                let number = |k: &str| match inner.and_then(|r| r.get(k)) {
                    Some(Json::Num(n)) => *n,
                    _ => 0.0,
                };
                let fire =
                    (kind == Some("test_fire")).then(|| (number("power_pct"), number("seconds")));
                let total = if fire.is_some() {
                    2
                } else if kind == Some("vector") {
                    let list = |k: &str| {
                        inner
                            .and_then(|r| r.get(k))
                            .and_then(Json::as_array)
                            .unwrap_or_default()
                    };
                    let (paths, ops) = (list("paths"), list("operations"));
                    let covered = paths.iter().all(|p| {
                        let layer = p.get("layer").and_then(Json::as_str);
                        layer.is_some()
                            && ops
                                .iter()
                                .any(|o| o.get("layer").and_then(Json::as_str) == layer)
                    });
                    if paths.is_empty() || ops.is_empty() || !covered {
                        return refusal(
                            422,
                            "bad_operation",
                            "every path has an operation for its layer",
                        );
                    }
                    paths
                        .iter()
                        .map(|p| {
                            p.get("points")
                                .and_then(Json::as_array)
                                .map_or(0, <[Json]>::len) as u64
                        })
                        .sum()
                } else {
                    let text = inner
                        .and_then(|r| r.get("text"))
                        .and_then(Json::as_str)
                        .unwrap_or("");
                    if text.is_empty() {
                        return refusal(
                            400,
                            "bad_request",
                            "a gcode request has the program in `text`",
                        );
                    }
                    text.lines().count() as u64
                };
                let id = format!("w-{}", st.next);
                st.next += 1;
                let job = SimJob {
                    id,
                    state: "queued",
                    done: 0,
                    total,
                    fire,
                    locked: st.authorizes,
                };
                let mut json = job_json(&machine, &job);
                if st.authorizes {
                    json = json.replacen('{', &format!("{{\"toolpath_sha256\":\"{JOB_HASH}\","), 1);
                }
                st.jobs.push(job);
                return answer(201, json);
            }
            let Some(rest) = path.strip_prefix("/api/v1/work/jobs/") else {
                return refusal(404, "not_found", "");
            };
            let (id, verb) = rest.split_once('/').unwrap_or((rest, ""));
            let (latched, slow) = (st.latched, st.slow);
            let Some(job) = st.jobs.iter_mut().find(|j| j.id == id) else {
                return refusal(404, "unknown_job", "");
            };
            let mut started = false;
            let mut fired = None;
            match (method, verb) {
                ("GET", "") => {
                    // a running job goes half of its way at each reading
                    if job.state == "running" {
                        let step = if slow { 1 } else { job.total.div_ceil(2) };
                        job.done = (job.done + step).min(job.total);
                        if job.done >= job.total {
                            job.state = "done";
                        }
                    }
                }
                ("POST", "authorize") if job.state == "queued" => job.locked = false,
                ("POST", "start") if job.state == "queued" => {
                    if latched {
                        return refusal(409, "laser_estop_latched", "the machine is latched");
                    }
                    if job.locked {
                        return refusal(409, "authorization_required", "");
                    }
                    fired = job.fire;
                    job.state = "running";
                    started = true;
                }
                ("POST", "pause") if job.state == "running" => job.state = "paused",
                ("POST", "resume") if job.state == "paused" => job.state = "running",
                ("POST", "cancel") if matches!(job.state, "queued" | "running" | "paused") => {
                    let was_active = job.state != "queued";
                    job.state = "cancelled";
                    let json = job_json(&machine, job);
                    if was_active {
                        st.latched = true;
                    }
                    return answer(200, json);
                }
                ("POST", _) => return refusal(409, "not_in_state", "the job is not in that state"),
                _ => return refusal(404, "not_found", ""),
            }
            let json = job_json(&machine, job);
            if let Some(shot) = fired {
                st.fires.push(shot);
            }
            if started {
                // the adjustment of a job goes back to what it was planned with when the next one starts
                st.pct = (100.0, 100.0);
            }
            answer(200, json)
        }
    }

    impl sc::Transport for LaserSim {
        fn send(&self, r: &sc::Request) -> Result<sc::Reply, sc::TransportError> {
            let (status, body) = self.handle(&r.method, &r.path, r.bearer(), r.body.as_deref());
            Ok(sc::Reply { status, body })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::sim::LaserSim;
    use super::*;
    use eh3d_serverclient::sim::{Fault, SimServer};

    const PROGRAM: &str = "G21\nG90\nM4 S0\nG0 X0 Y0\nG1 X10 Y0 S300 F600\nS0\nM5\nM2\n";

    fn link(token: &str) -> sc::Settings {
        let mut s = sc::Settings::default();
        s.set("server_address", "10.0.0.2:18200").unwrap();
        s.set("server_token", token).unwrap();
        s.set("server_machine", "laser-1").unwrap();
        s.set("server_retries", "0").unwrap();
        s
    }

    fn conn(sim: &LaserSim, token: &str) -> Conn {
        Conn::over(
            sc::Client::new(link(token), Box::new(sim.clone())),
            "laser-1",
            sc::Lang::En,
        )
    }

    fn settings(address: &str, machine: &str) -> ServerSettings {
        ServerSettings {
            server_address: address.to_string(),
            server_token: "secret-token".to_string(),
            server_machine: machine.to_string(),
            ..ServerSettings::default()
        }
    }

    fn wait_over(f: &Follow) -> Snapshot {
        for _ in 0..400 {
            let s = f.snapshot();
            if s.over {
                return s;
            }
            thread::sleep(Duration::from_millis(25));
        }
        panic!("the following did not end: {:?}", f.snapshot());
    }

    #[test]
    fn a_client_needs_an_address_and_a_machine_that_can_go_in_a_path() {
        assert!(Client::from_settings(&settings("10.0.0.2:18200", "laser-1"), Lang::En).is_some());
        for (address, machine) in [
            ("", "laser-1"),
            ("10.0.0.2:18200", ""),
            ("10.0.0.2:18200", "../admin"),
            ("10.0.0.2:18200", "a b"),
            ("10.0.0.2:18200", "a/b"),
            ("10.0.0.2:18200", &"m".repeat(65)),
        ] {
            assert!(
                Client::from_settings(&settings(address, machine), Lang::En).is_none(),
                "{address:?} {machine:?}"
            );
        }
        assert!(safe_segment("laser_1-b") && !safe_segment("") && !safe_segment("a.b"));
    }

    #[test]
    fn the_token_kept_for_one_server_is_not_given_to_another() {
        let dir = std::env::temp_dir().join(format!("phoenix-laser-two-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("laser.cfg");
        let vault = sc::MemoryVault::default();
        let read = |text: &str| {
            std::fs::write(&file, text).unwrap();
            let mut s = crate::vconfig::load(&file).unwrap().server;
            resolve_token(&mut s, &file, Some(&vault));
            s.server_token
        };
        let first = "[server]\nserver_address = 10.20.30.40:18200\n";
        assert_eq!(
            read(&format!("{first}server_token = tok-first\n")),
            "tok-first"
        );
        assert!(read("[server]\nserver_address = 10.20.30.41:18200\n").is_empty());
        assert_eq!(read(first), "tok-first");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_token_moves_from_the_settings_file_to_the_keychain_by_the_one_switch_of_the_client() {
        let dir =
            std::env::temp_dir().join(format!("phoenix-laser-keychain-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("laser.cfg");
        let text = "[text]\nmax_minutes = 120\n[server]\nserver_address = 10.20.30.40:18200\nserver_token = tok-in-file\nserver_machine = laser-1\n";
        std::fs::write(&file, text).unwrap();
        let vault = sc::MemoryVault::default();
        let mut s = crate::vconfig::load(&file).unwrap().server;
        assert!(s.server_token_keychain, "on by default");
        assert!(resolve_token(&mut s, &file, Some(&vault)).is_none());
        assert_eq!(s.server_token, "tok-in-file");
        let written = std::fs::read_to_string(&file).unwrap();
        assert!(!written.contains("tok-in-file"), "{written}");
        assert!(written.contains("max_minutes = 120"), "{written}");
        // read again: the file has no token, the keychain has it
        let mut again = crate::vconfig::load(&file).unwrap().server;
        assert!(again.server_token.is_empty());
        resolve_token(&mut again, &file, Some(&vault));
        assert_eq!(again.server_token, "tok-in-file");
        // the switch off: the token stays in the file and the keychain is not asked
        std::fs::write(
            &file,
            "[server]\nserver_token = tok-off\nserver_token_keychain = off\n",
        )
        .unwrap();
        let other = sc::MemoryVault::default();
        let mut off = crate::vconfig::load(&file).unwrap().server;
        assert!(!off.server_token_keychain);
        resolve_token(&mut off, &file, Some(&other));
        assert_eq!(off.server_token, "tok-off");
        assert!(std::fs::read_to_string(&file).unwrap().contains("tok-off"));
        // no keychain: it stays in the file, with a warning
        std::fs::write(&file, "[server]\nserver_token = tok-plain\n").unwrap();
        let mut plain = crate::vconfig::load(&file).unwrap().server;
        assert!(resolve_token(&mut plain, &file, None).is_some());
        assert_eq!(plain.server_token, "tok-plain");
        // a value that is not a switch is refused by the reader
        std::fs::write(&file, "[server]\nserver_token_keychain = maybe\n").unwrap();
        assert!(crate::vconfig::load(&file).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_client_takes_the_limits_and_the_language_from_the_settings_and_never_shows_the_token() {
        let s = ServerSettings {
            server_timeout_s: 30,
            server_retries: 4,
            server_mdns: true,
            ..settings("10.20.30.40:18200", "laser-1")
        };
        let c = Client::from_settings(&s, Lang::Pt).unwrap();
        let l = c.link_settings();
        assert_eq!(
            (l.server_timeout_s, l.server_retries, l.server_mdns),
            (30, 4, true)
        );
        assert_eq!(l.server_address, "10.20.30.40:18200");
        assert!(c.has_token());
        assert!(
            !c.token_in_clear(),
            "a private network of the person is no warning"
        );
        let public =
            Client::from_settings(&settings("203.0.113.5:18200", "laser-1"), Lang::En).unwrap();
        assert!(public.token_in_clear(), "a public address over plain HTTP");
        for shown in [format!("{c:?}"), format!("{s:?}")] {
            assert!(!shown.contains("secret-token"), "{shown}");
        }
        // a tunnel in front of the server is not a warning, and no token is not one either
        let tunnel =
            Client::from_settings(&settings("https://example.org", "laser-1"), Lang::En).unwrap();
        assert!(!tunnel.token_in_clear());
        let none = ServerSettings {
            server_token: String::new(),
            ..settings("10.0.0.2:18200", "laser-1")
        };
        if std::env::var(TOKEN_ENV).is_err() {
            assert!(!Client::from_settings(&none, Lang::En).unwrap().has_token());
        }
    }

    #[test]
    fn a_job_and_a_machine_are_read_from_what_the_server_says() {
        let j = JobInfo::from_json(
            &Json::parse("{\"id\":\"w-1\",\"state\":\"running\",\"done\":30,\"total\":120,\"message\":\"x\"}")
                .unwrap(),
        );
        assert_eq!(
            (j.id.as_str(), j.done, j.total, j.percent()),
            ("w-1", 30, 120, 25)
        );
        assert!(j.active() && !j.finished() && !j.held());
        for (state, finished, active, held) in [
            ("queued", false, false, false),
            ("paused", false, true, true),
            ("done", true, false, false),
            ("failed", true, false, false),
            ("cancelled", true, false, false),
        ] {
            let j = JobInfo {
                state: state.to_string(),
                ..JobInfo::default()
            };
            assert_eq!(
                (j.finished(), j.active(), j.held()),
                (finished, active, held),
                "{state}"
            );
        }
        assert_eq!(JobInfo::default().percent(), 0, "no total, no division");
        assert_eq!(
            JobInfo {
                done: 500,
                total: 100,
                ..JobInfo::default()
            }
            .percent(),
            100
        );
        let m = MachineInfo::from_json(
            &Json::parse("{\"id\":\"laser-1\",\"name\":\"L\",\"state\":\"busy\",\"detail\":{\"estop_latched\":true,\"beam_on\":false}}")
                .unwrap(),
        );
        assert_eq!(
            (m.state.as_str(), m.latched, m.beam_on),
            ("busy", true, false)
        );
        // a machine with no detail is not latched
        assert!(!MachineInfo::from_json(&Json::parse("{\"id\":\"a\"}").unwrap()).latched);
    }

    #[test]
    fn the_request_names_the_machine_the_application_and_the_program_and_escapes_the_text() {
        let body = job_request("laser-1", "plate \"1\"", "G1 X1\n(a\\b)\n");
        let v = Json::parse(&body).expect("the request is JSON");
        assert_eq!(v.get("machine").and_then(Json::as_str), Some("laser-1"));
        assert_eq!(v.get("app").and_then(Json::as_str), Some(APP));
        assert_eq!(v.get("name").and_then(Json::as_str), Some("plate \"1\""));
        let r = v.get("request").unwrap();
        assert_eq!(r.get("kind").and_then(Json::as_str), Some("gcode"));
        assert_eq!(
            r.get("text").and_then(Json::as_str),
            Some("G1 X1\n(a\\b)\n")
        );
    }

    #[test]
    fn the_program_is_checked_against_the_limits_of_the_machine_before_it_leaves() {
        let s = Settings::default();
        assert!(check_before_send(PROGRAM, &s).is_ok());
        // over the limit of power of the machine
        let mut limited = Settings::default();
        limited.machine.max_power_percent = 10.0;
        let e = check_before_send(PROGRAM, &limited).unwrap_err();
        assert!(e.contains("not sent"), "{e}");
        // outside of the bed
        let mut small = Settings::default();
        small.machine.bed_mm = Some((5.0, 5.0));
        assert!(check_before_send(PROGRAM, &small).is_err());
        // a program of too many lines or bytes
        let long = "G1 X1\n".repeat(MAX_LINES + 1);
        assert!(check_before_send(&long, &s).unwrap_err().contains("lines"));
        let big = "#".repeat(MAX_SEND_BYTES + 1);
        assert!(check_before_send(&big, &s).unwrap_err().contains("larger"));
    }

    #[test]
    fn nothing_over_forty_percent_leaves_unless_the_file_raises_the_limit_of_what_is_sent() {
        // PROGRAM burns at S300 of 1000: 30 %
        let s = Settings::default();
        assert_eq!(send_power_cap(&s), 40.0);
        assert!(check_before_send(PROGRAM, &s).is_ok());
        let hot = PROGRAM.replace("S300", "S450");
        let e = check_before_send(&hot, &s).unwrap_err();
        assert!(
            e.contains("not sent") && e.contains("max_power_percent of [send]"),
            "{e}"
        );
        // raising the limit of what is sent lets it through, the limit of the machine still holds
        let mut raised = Settings::default();
        raised.send.max_power_percent = 60.0;
        assert_eq!(send_power_cap(&raised), 60.0);
        assert!(check_before_send(&hot, &raised).is_ok());
        raised.machine.max_power_percent = 30.0;
        assert_eq!(send_power_cap(&raised), 30.0);
        let e = check_before_send(&hot, &raised).unwrap_err();
        assert!(e.contains("not sent") && !e.contains("of [send]"), "{e}");
        // a test fire at 41 % is over the cap, at 40 % it is not
        assert!(check_test_fire(40.0, 0.1, &s).is_ok());
        let e = check_test_fire(41.0, 0.1, &s).unwrap_err();
        assert!(
            e.contains("nothing is fired") && e.contains("[send]"),
            "{e}"
        );
        // a layer of a drawing that asks for more says so
        let (job, _) = vector_job(&plate(), &plate_settings()).unwrap();
        let mut strict = plate_settings();
        strict.send.max_power_percent = 20.0;
        let e = check_vector_before_send(&job, &strict).unwrap_err();
        assert!(e.contains("asks for") && e.contains("[send]"), "{e}");
    }

    #[test]
    fn a_program_that_reaches_a_forbidden_zone_or_meets_a_pressed_stop_is_not_sent() {
        use crate::guard::{Estop, Zone, ZoneKind};
        // PROGRAM burns from 0, 0 to 10, 0
        let mut zoned = Settings::default();
        zoned.zones.push(Zone {
            name: "clamp".to_string(),
            x_mm: 4.0,
            y_mm: -1.0,
            width_mm: 2.0,
            height_mm: 2.0,
            kind: ZoneKind::NoBurn,
            margin_mm: 0.0,
        });
        let e = check_before_send(PROGRAM, &zoned).unwrap_err();
        assert!(
            e.contains("not sent") && e.contains("forbidden zone clamp"),
            "{e}"
        );
        zoned.zones[0].y_mm = 5.0;
        assert!(check_before_send(PROGRAM, &zoned).is_ok());
        let mut stopped = Settings::default();
        stopped.interlocks.estop = Estop::Pressed;
        let e = check_before_send(PROGRAM, &stopped).unwrap_err();
        assert!(e.contains("emergency stop is pressed"), "{e}");
        // a required enclosure whose state is not known stops it as well
        let mut lid = Settings::default();
        lid.interlocks.require_enclosure = true;
        assert!(check_before_send(PROGRAM, &lid).is_err());
        lid.interlocks.enclosure = crate::guard::Enclosure::Closed;
        assert!(check_before_send(PROGRAM, &lid).is_ok());
    }

    #[test]
    fn a_vector_job_and_a_test_fire_are_stopped_by_the_zones_and_the_interlocks_of_the_settings() {
        use crate::guard::{Estop, Zone, ZoneKind};
        let (job, _) = vector_job(&plate(), &plate_settings()).unwrap();
        let mut zoned = plate_settings();
        zoned.zones.push(Zone {
            name: "fixture".to_string(),
            x_mm: -1.0,
            y_mm: -1.0,
            width_mm: 500.0,
            height_mm: 500.0,
            kind: ZoneKind::NoGo,
            margin_mm: 0.0,
        });
        let e = check_vector_before_send(&job, &zoned).unwrap_err();
        assert!(e.contains("reaches the forbidden zone fixture"), "{e}");
        let mut stopped = plate_settings();
        stopped.interlocks.estop = Estop::Pressed;
        let e = check_vector_before_send(&job, &stopped).unwrap_err();
        assert!(e.contains("emergency stop is pressed"), "{e}");
        // a test fire has no path: zones do not matter, the interlocks do
        assert!(check_test_fire(1.0, 0.1, &zoned).is_ok());
        let e = check_test_fire(1.0, 0.1, &stopped).unwrap_err();
        assert!(
            e.contains("nothing is fired") && e.contains("emergency stop"),
            "{e}"
        );
    }

    #[test]
    fn a_program_is_sent_started_and_followed_to_its_end() {
        let sim = LaserSim::new("op", "adm");
        let mut c = conn(&sim, "op");
        assert_eq!(c.health().unwrap().status, "ok");
        let m = c.machine().unwrap();
        assert_eq!((m.state.as_str(), m.latched), ("idle", false));
        let job = c.send("plate", PROGRAM).unwrap();
        assert_eq!((job.state.as_str(), job.total), ("running", 8));
        assert_eq!(c.machine().unwrap().state, "busy");
        // the job goes on at each reading and ends
        let mut seen = vec![];
        for _ in 0..4 {
            let j = c.job(&job.id).unwrap();
            seen.push((j.state.clone(), j.done));
            if j.finished() {
                break;
            }
        }
        assert_eq!(seen.last().unwrap(), &("done".to_string(), 8));
        assert!(!sim.latched(), "a job that ends well latches nothing");
        // the requests went to the routes of the generic queue, with the program in `text` and the application `laser`
        let calls = sim.seen();
        assert!(calls.contains(&"POST /api/v1/work/jobs".to_string()));
        assert!(calls.contains(&format!("POST /api/v1/work/jobs/{}/start", job.id)));
        let body = Json::parse(
            &sim.bodies()[calls
                .iter()
                .position(|c| c == "POST /api/v1/work/jobs")
                .unwrap()],
        )
        .unwrap();
        assert_eq!(body.get("app").and_then(Json::as_str), Some("laser"));
        assert_eq!(
            body.get("request")
                .and_then(|r| r.get("text"))
                .and_then(Json::as_str),
            Some(PROGRAM)
        );
    }

    #[test]
    fn the_stop_is_an_emergency_stop_that_latches_the_machine_and_only_an_administrator_releases_it(
    ) {
        let sim = LaserSim::new("op", "adm");
        let mut c = conn(&sim, "op");
        let job = c.send("plate", PROGRAM).unwrap();
        let stopped = c.order(&job.id, Order::Stop).unwrap();
        assert_eq!(stopped.state, "cancelled");
        assert!(sim.latched());
        assert!(c.machine().unwrap().latched);
        // a latched machine is not sent a program: nothing leaves
        let before = sim.seen().len();
        let e = c.send("again", PROGRAM).unwrap_err();
        assert!(e.text.contains("emergency stop"), "{e}");
        assert!(
            !sim.seen()[before..]
                .iter()
                .any(|r| r == "POST /api/v1/work/jobs"),
            "{:?}",
            sim.seen()
        );
        // the operator cannot release it, the administrator can, and then a program goes
        let denied = c.release().unwrap_err();
        assert!(!denied.needs_login && sim.latched(), "{denied}");
        let mut admin = conn(&sim, "adm");
        assert!(admin.release().unwrap());
        assert!(!sim.latched());
        assert!(!admin.release().unwrap(), "nothing was latched");
        assert!(c.send("again", PROGRAM).is_ok());
        // a job that already ended is not stopped again, and a stop of a job that is only held latches too
        let e = c.order(&job.id, Order::Stop).unwrap_err();
        assert!(!e.text.is_empty());
        let held = c.send("held", PROGRAM).unwrap();
        assert_eq!(c.order(&held.id, Order::Pause).unwrap().state, "paused");
        assert_eq!(c.order(&held.id, Order::Stop).unwrap().state, "cancelled");
        assert!(sim.latched());
    }

    #[test]
    fn a_job_can_be_held_and_let_go_on() {
        let sim = LaserSim::new("op", "adm");
        let mut c = conn(&sim, "op");
        let job = c.send("plate", PROGRAM).unwrap();
        assert_eq!(c.order(&job.id, Order::Pause).unwrap().state, "paused");
        assert!(c.job(&job.id).unwrap().held());
        assert_eq!(c.order(&job.id, Order::Resume).unwrap().state, "running");
        // an order the state does not allow is the refusal of the server
        let e = c.order(&job.id, Order::Resume).unwrap_err();
        assert!(!e.text.is_empty() && !e.needs_login);
        // an id with a slash cannot change where the request goes
        assert!(c.order("../x", Order::Stop).is_err());
        assert!(c.job("a b").is_err());
        assert!(!sim.seen().iter().any(|r| r.contains("..")));
    }

    #[test]
    fn an_adjustment_is_a_whole_percent_inside_the_floor_the_ceiling_and_the_range_of_the_settings()
    {
        let s = Settings::default();
        assert!(check_adjust(Some(80.0), None, &s).is_ok());
        assert!(check_adjust(None, Some(50.0), &s).is_ok());
        assert!(check_adjust(Some(100.0), Some(100.0), &s).is_ok());
        for (p, v) in [
            (None, None),
            (Some(80.5), None),
            (Some(f64::NAN), None),
            (Some(f64::INFINITY), None),
            (None, Some(9.0)),
            (Some(0.0), None),
            (Some(-20.0), None),
            (Some(201.0), None),
            // over the range of the settings, which ends at 100 % by default
            (Some(120.0), None),
            (None, Some(150.0)),
        ] {
            assert!(check_adjust(p, v, &s).is_err(), "{p:?} {v:?}");
        }
        // a settings file that widens the range lets a raise through the check, never past the ceiling
        let mut wide = Settings::default();
        wide.live.power_max_percent = 150.0;
        assert!(check_adjust(Some(120.0), None, &wide).is_ok());
        assert!(check_adjust(Some(151.0), None, &wide).is_err());
        assert_eq!(adjust_request(Some(80.0), None), "{\"power_pct\":80}");
        assert_eq!(
            adjust_request(Some(80.0), Some(120.0)),
            "{\"power_pct\":80,\"speed_pct\":120}"
        );
        assert_eq!(adjust_request(None, Some(95.0)), "{\"speed_pct\":95}");
    }

    #[test]
    fn a_job_that_runs_is_adjusted_inside_the_bounds_and_nothing_leaves_when_it_would_be_refused() {
        let sim = LaserSim::new("op", "adm");
        let s = Settings::default();
        let mut wide = Settings::default();
        wide.live.power_max_percent = 150.0;
        let mut c = conn(&sim, "op");
        c.send("plate", PROGRAM).unwrap();
        let posts = |sim: &LaserSim| {
            sim.seen()
                .iter()
                .filter(|r| r.ends_with("/laser/adjust"))
                .count()
        };
        // the server has the adjustment off (its default): nothing is sent
        let off = c.adjust(Some(80.0), None, &s).unwrap_err();
        assert!(off.text.contains("laser_live_adjust"), "{}", off.text);
        assert_eq!(posts(&sim), 0);
        sim.allow_adjust(100.0, 100.0);
        let done = c.adjust(Some(80.0), None, &s).unwrap();
        assert_eq!(
            (
                done.power_pct,
                done.speed_pct,
                done.was_power_pct,
                done.applied_to.as_str()
            ),
            (80.0, 100.0, 100.0, "simulator")
        );
        assert_eq!(sim.adjusted(), (80.0, 100.0));
        assert_eq!(posts(&sim), 1);
        // a raise the settings let through is stopped by the bounds the server gave for the job, before it is sent
        let over = c.adjust(Some(120.0), None, &wide).unwrap_err();
        assert!(over.text.contains("over the most"), "{}", over.text);
        // a slower head, which the server does not allow by default (speed from 100)
        let slow = c.adjust(None, Some(80.0), &s).unwrap_err();
        assert!(slow.text.contains("under the least"), "{}", slow.text);
        assert_eq!(posts(&sim), 1);
        assert_eq!(sim.adjusted(), (80.0, 100.0));
        // a server that lets the speed go down takes it
        sim.allow_adjust(150.0, 50.0);
        assert_eq!(c.adjust(None, Some(80.0), &s).unwrap().speed_pct, 80.0);
        assert_eq!(c.adjust(Some(120.0), None, &wide).unwrap().power_pct, 120.0);
        // a value that is not a whole percent does not leave
        let before = posts(&sim);
        assert!(c.adjust(Some(80.5), None, &s).is_err());
        assert_eq!(posts(&sim), before);
        // the machine latched: refused with the reason and nothing is sent
        sim.latch();
        let latched = c.adjust(Some(70.0), None, &s).unwrap_err();
        assert!(latched.text.contains("emergency stop"), "{}", latched.text);
        assert_eq!(posts(&sim), before);
    }

    #[test]
    fn the_adjustment_is_refused_when_no_job_runs_and_by_a_server_that_does_not_know_it() {
        let s = Settings::default();
        let sim = LaserSim::new("op", "adm");
        sim.allow_adjust(100.0, 100.0);
        let mut c = conn(&sim, "op");
        // no job: nothing to adjust
        let idle = c.adjust(Some(80.0), None, &s).unwrap_err();
        assert!(idle.text.contains("no job"), "{}", idle.text);
        let old = LaserSim::new("op", "adm");
        old.old_server();
        let mut c = conn(&old, "op");
        c.send("plate", PROGRAM).unwrap();
        let e = c.adjust(Some(80.0), None, &s).unwrap_err();
        assert!(e.text.contains("older"), "{}", e.text);
        assert!(!old.seen().iter().any(|r| r.ends_with("/laser/adjust")));
        // the machine of an old server says nothing of the adjustment
        assert!(c.machine().unwrap().live_adjust.is_none());
        assert!(conn(&sim, "op").machine().unwrap().live_adjust.is_some());
    }

    #[test]
    fn the_follower_adjusts_the_job_it_follows_and_a_refusal_does_not_stop_the_job() {
        let sim = LaserSim::new("op", "adm");
        sim.allow_adjust(100.0, 100.0);
        let long = format!(
            "G21\nG90\nM4 S0\n{}M5\nM2\n",
            "G1 X1 Y1 S100 F600\n".repeat(50)
        );
        let f = Follow::start_over(conn(&sim, "op"), "long".into(), long);
        f.pause();
        for _ in 0..200 {
            if f.snapshot().info.as_ref().is_some_and(JobInfo::held) {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let s = Settings::default();
        f.adjust(Some(60.0), Some(100.0), &s);
        let answer = |f: &Follow| {
            for _ in 0..400 {
                if let Some(a) = f.snapshot().adjusted {
                    return a;
                }
                thread::sleep(Duration::from_millis(10));
            }
            panic!("no answer to the adjustment");
        };
        let done = answer(&f).unwrap();
        assert_eq!((done.power_pct, done.speed_pct), (60.0, 100.0));
        assert_eq!(sim.adjusted(), (60.0, 100.0));
        // a refusal is told and the job is neither ended nor in error
        f.adjust(Some(130.0), None, &s);
        let refused = answer(&f).unwrap_err();
        assert!(refused.contains("range of [live]"), "{refused}");
        let snap = f.snapshot();
        assert!(!snap.over && snap.error.is_none());
        assert_eq!(sim.adjusted(), (60.0, 100.0));
        f.resume();
        let end = wait_over(&f);
        assert_eq!(end.info.as_ref().map(|i| i.state.as_str()), Some("done"));
    }

    #[test]
    fn the_follower_sends_follows_and_ends_with_the_job() {
        let sim = LaserSim::new("op", "adm");
        let f = Follow::start_over(conn(&sim, "op"), "plate".into(), PROGRAM.into());
        let s = wait_over(&f);
        assert_eq!(s.error, None);
        let info = s.info.unwrap();
        assert_eq!((info.state.as_str(), info.percent()), ("done", 100));
        assert_eq!(s.link, Some(Link::Connected));
        assert_eq!(
            s.latched, None,
            "a job that ended well says nothing of the latch"
        );
    }

    #[test]
    fn the_follower_stops_the_job_and_tells_that_the_machine_is_latched() {
        let sim = LaserSim::new("op", "adm");
        // a long program, so that it is still running when the order comes
        let long = format!(
            "G21\nG90\nM4 S0\n{}M5\nM2\n",
            "G1 X1 Y1 S100 F600\n".repeat(50)
        );
        let f = Follow::start_over(conn(&sim, "op"), "long".into(), long);
        f.pause();
        for _ in 0..200 {
            if f.snapshot().info.as_ref().is_some_and(JobInfo::held) {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        f.stop();
        let s = wait_over(&f);
        assert_eq!(s.info.as_ref().map(|i| i.state.as_str()), Some("cancelled"));
        assert_eq!(s.latched, Some(true));
        assert!(sim.latched());
    }

    #[test]
    fn a_refusal_ends_the_following_with_its_reason_and_a_bad_token_asks_for_a_login() {
        let sim = LaserSim::new("op", "adm");
        sim.latch();
        let f = Follow::start_over(conn(&sim, "op"), "plate".into(), PROGRAM.into());
        let s = wait_over(&f);
        assert!(s.error.unwrap().contains("emergency stop"));
        assert!(s.info.is_none());
        // a token the server does not know is a login that is gone
        let f = Follow::start_over(
            conn(&LaserSim::new("op", "adm"), "wrong"),
            "p".into(),
            PROGRAM.into(),
        );
        let s = wait_over(&f);
        assert!(s.error.is_some());
        assert_eq!(s.link, Some(Link::LoggedOut));
    }

    /// The stand-in of the server, with the requests of one kind answered by a refusal while the switch is on.
    #[derive(Clone)]
    struct Failing {
        sim: LaserSim,
        method: &'static str,
        ends: &'static str,
        status: u16,
        on: Arc<AtomicBool>,
    }

    impl sc::Transport for Failing {
        fn send(&self, r: &sc::Request) -> Result<sc::Reply, sc::TransportError> {
            if self.on.load(Ordering::SeqCst)
                && r.method == self.method
                && r.path.contains(self.ends)
            {
                return Ok(sc::Reply {
                    status: self.status,
                    body: "{\"error\":\"internal\",\"detail\":\"\"}".to_string(),
                });
            }
            sc::Transport::send(&self.sim, r)
        }
    }

    fn over(failing: &Failing) -> Conn {
        Conn::over(
            sc::Client::new(link("op"), Box::new(failing.clone())),
            "laser-1",
            sc::Lang::En,
        )
    }

    fn held_over(failing: &Failing) -> Follow {
        let long = format!(
            "G21\nG90\nM4 S0\n{}M5\nM2\n",
            "G1 X1 Y1 S100 F600\n".repeat(50)
        );
        let again = failing.clone();
        let f = Follow::spawn(
            over(failing),
            Some(Box::new(move || over(&again))),
            "long".into(),
            long,
        );
        f.pause();
        wait_until(&f, |s| s.info.as_ref().is_some_and(JobInfo::held));
        f
    }

    fn wait_until(f: &Follow, what: impl Fn(&Snapshot) -> bool) -> Snapshot {
        for _ in 0..400 {
            let s = f.snapshot();
            if what(&s) {
                return s;
            }
            thread::sleep(Duration::from_millis(25));
        }
        panic!("the following did not get there: {:?}", f.snapshot());
    }

    #[test]
    fn a_stop_that_does_not_arrive_is_told_and_sent_again_until_it_does() {
        let sim = LaserSim::new("op", "adm");
        let failing = Failing {
            sim: sim.clone(),
            method: "POST",
            ends: "/cancel",
            status: 500,
            on: Arc::new(AtomicBool::new(true)),
        };
        let f = held_over(&failing);
        f.stop();
        let s = wait_until(&f, |s| s.stop_unanswered);
        assert!(
            !s.over && s.error.is_none() && s.order_error.is_some(),
            "{s:?}"
        );
        assert!(!sim.latched());
        // the server answers again: the stop that was asked for arrives with nothing pressed
        failing.on.store(false, Ordering::SeqCst);
        let s = wait_over(&f);
        assert_eq!(s.info.as_ref().map(|i| i.state.as_str()), Some("cancelled"));
        assert!(!s.stop_unanswered && s.order_error.is_none());
        assert_eq!(s.latched, Some(true));
        assert!(sim.latched());
    }

    #[test]
    fn a_job_the_server_gives_no_news_of_is_not_taken_as_ended_and_can_be_stopped() {
        let sim = LaserSim::new("op", "adm");
        let failing = Failing {
            sim: sim.clone(),
            method: "GET",
            ends: "/work/jobs/",
            status: 401,
            on: Arc::new(AtomicBool::new(false)),
        };
        let f = held_over(&failing);
        failing.on.store(true, Ordering::SeqCst);
        let s = wait_until(&f, |s| s.error.is_some());
        assert!(!s.over, "{s:?}");
        f.stop();
        let s = wait_over(&f);
        assert_eq!(s.info.as_ref().map(|i| i.state.as_str()), Some("cancelled"));
        assert_eq!(s.error, None);
        assert!(sim.latched());
    }

    /// The stand-in of the server, with the reading of a job left hanging while the switch is on: the answer is worked out when the request arrives and is given when the switch goes off.
    #[derive(Clone)]
    struct Hanging {
        sim: LaserSim,
        on: Arc<AtomicBool>,
        held: Arc<AtomicBool>,
    }

    impl sc::Transport for Hanging {
        fn send(&self, r: &sc::Request) -> Result<sc::Reply, sc::TransportError> {
            let reply = sc::Transport::send(&self.sim, r);
            if r.method == "GET" && r.path.contains("/work/jobs/") {
                // at the most 10 s, so that a test that fails does not leave the thread behind for ever
                for _ in 0..1000 {
                    if !self.on.load(Ordering::SeqCst) {
                        break;
                    }
                    self.held.store(true, Ordering::SeqCst);
                    thread::sleep(Duration::from_millis(10));
                }
            }
            reply
        }
    }

    #[test]
    fn the_stop_does_not_wait_for_a_reading_of_the_job_that_hangs() {
        let sim = LaserSim::new("op", "adm");
        let hanging = Hanging {
            sim: sim.clone(),
            on: Arc::new(AtomicBool::new(false)),
            held: Arc::new(AtomicBool::new(false)),
        };
        let over = |h: &Hanging| {
            Conn::over(
                sc::Client::new(link("op"), Box::new(h.clone())),
                "laser-1",
                sc::Lang::En,
            )
        };
        let long = format!(
            "G21\nG90\nM4 S0\n{}M5\nM2\n",
            "G1 X1 Y1 S100 F600\n".repeat(50)
        );
        let again = hanging.clone();
        let f = Follow::spawn(
            over(&hanging),
            Some(Box::new(move || over(&again))),
            "long".into(),
            long,
        );
        f.pause();
        wait_until(&f, |s| s.info.as_ref().is_some_and(JobInfo::held));
        hanging.on.store(true, Ordering::SeqCst);
        for _ in 0..200 {
            if hanging.held.load(Ordering::SeqCst) {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(hanging.held.load(Ordering::SeqCst), "no reading hangs");
        f.stop();
        for _ in 0..200 {
            if f.snapshot().over {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(
            sim.latched(),
            "the stop waited for the reading that hangs: {:?}",
            sim.seen()
        );
        let s = f.snapshot();
        assert!(s.over, "{s:?}");
        assert_eq!(s.info.as_ref().map(|i| i.state.as_str()), Some("cancelled"));
        // the old answer arrives now: it does not bring the job back
        hanging.on.store(false, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(200));
        let s = f.snapshot();
        assert!(s.over, "{s:?}");
        assert_eq!(s.info.as_ref().map(|i| i.state.as_str()), Some("cancelled"));
        assert_eq!(s.latched, Some(true));
    }

    #[test]
    fn the_connection_of_a_stop_waits_little_at_first_and_never_more_than_the_settings_say() {
        let s = ServerSettings {
            server_timeout_s: 15,
            server_retries: 2,
            ..settings("10.0.0.2:18200", "laser-1")
        };
        let client = Client::from_settings(&s, Lang::En).unwrap();
        for (failed, seconds) in [(0, 3), (1, 6), (2, 12), (3, 15), (u32::MAX, 15)] {
            let conn = client.connect_for_stop(failed);
            let link = conn.inner.settings();
            assert_eq!((link.server_timeout_s, link.server_retries), (seconds, 0));
        }
        let quick = ServerSettings {
            server_timeout_s: 1,
            ..s
        };
        let client = Client::from_settings(&quick, Lang::En).unwrap();
        assert_eq!(
            client.connect_for_stop(4).inner.settings().server_timeout_s,
            1
        );
    }

    #[test]
    fn dropping_the_follower_does_not_stop_the_job_on_the_server() {
        let sim = LaserSim::new("op", "adm");
        let long = format!(
            "G21\nG90\nM4 S0\n{}M5\nM2\n",
            "G1 X1 Y1 S100 F600\n".repeat(50)
        );
        let f = Follow::start_over(conn(&sim, "op"), "long".into(), long);
        for _ in 0..200 {
            if f.snapshot().info.is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        drop(f);
        thread::sleep(Duration::from_millis(50));
        assert!(!sim.seen().iter().any(|r| r.ends_with("/cancel")));
        assert!(!sim.latched());
    }

    #[test]
    fn a_server_that_is_not_there_is_told_apart_from_a_login_that_is_gone() {
        let sim = SimServer::new();
        let mut s = link("program-token");
        s.set("server_retries", "0").unwrap();
        let mut c = Conn::over(
            sc::Client::new(s, Box::new(sim.clone())),
            "laser-1",
            sc::Lang::En,
        );
        assert_eq!(c.health().unwrap().name, "eh3d-server");
        assert_eq!(c.link(), Link::Connected);
        // a server that refuses the connection
        sim.script(vec![Fault::NoConnection]);
        let e = c.health().unwrap_err();
        assert!(!e.needs_login && !e.text.is_empty());
        assert_eq!(c.link(), Link::Disconnected);
        // the double of the suite does not know the routes of the work queue: the refusal is the server's own, in words
        let e = c.machine().unwrap_err();
        assert!(!e.text.is_empty());
        for word in [
            Link::Unknown,
            Link::Connected,
            Link::Disconnected,
            Link::LoggedOut,
        ] {
            assert!(!link_word(word).is_empty());
        }
    }

    fn refused(code: &str, detail: &str) -> sc::ClientError {
        sc::ClientError::Server {
            status: 409,
            code: Some(code.to_string()),
            detail: detail.to_string(),
        }
    }

    const ALL_LANGS: [sc::Lang; 8] = [
        sc::Lang::En,
        sc::Lang::Es,
        sc::Lang::It,
        sc::Lang::De,
        sc::Lang::Fr,
        sc::Lang::Pt,
        sc::Lang::Zh,
        sc::Lang::Ja,
    ];

    #[test]
    fn a_head_found_elsewhere_is_told_in_each_language_when_refused_and_in_the_message_of_the_job()
    {
        let mut texts = Vec::new();
        for lang in ALL_LANGS {
            let refusal = error_message(&refused(POSITION_CHANGED, "X 1 Y 2"), lang);
            assert!(
                !refusal.contains(POSITION_CHANGED) && refusal.contains("X 1 Y 2"),
                "{refusal}"
            );
            assert_eq!(
                job_message("laser_position_changed: X 1 Y 2", lang),
                refusal
            );
            texts.push(refusal);
        }
        texts.sort();
        texts.dedup();
        assert_eq!(texts.len(), 8);
        assert_eq!(
            job_message("the controller did not answer", sc::Lang::Es),
            "the controller did not answer"
        );
    }

    #[test]
    fn the_refusals_of_the_laser_machine_are_told_in_each_of_the_eight_languages() {
        // the codes of the laser plugin are in the catalog of the suite, told in each language with a text of their own
        for code in [
            "laser_estop_latched",
            "laser_power_limit",
            "laser_feed_limit",
            "enclosure_open",
            "air_assist_off",
            "test_fire_refused",
        ] {
            assert!(sc::lookup(code).is_some(), "{code} is in the catalog");
            let mut texts: Vec<String> = ALL_LANGS
                .iter()
                .map(|l| error_message(&refused(code, ""), *l))
                .collect();
            assert!(
                texts.iter().all(|t| !t.is_empty() && !t.contains(code)),
                "{code}: {texts:?}"
            );
            texts.sort();
            texts.dedup();
            assert_eq!(texts.len(), 8, "{code}: a text for each language");
        }
        // the detail the server gave follows the text unless the text already holds it
        let t = error_message(
            &refused("laser_power_limit", "S900 on line 5"),
            sc::Lang::En,
        );
        assert!(t.ends_with(": S900 on line 5"), "{t}");
        // a code that the catalog knows is told with its own text, and the detail follows
        let known = error_message(&refused("bad_gcode", "line 3: no"), sc::Lang::En);
        assert_eq!(
            known,
            format!("{}: line 3: no", sc::text_for("bad_gcode", sc::Lang::En))
        );
        // a code nobody knows is the code
        assert_eq!(error_message(&refused("zzz", ""), sc::Lang::En), "zzz");
        // through the connection, in the language of the program
        let sim = LaserSim::new("op", "adm");
        sim.latch();
        let mut c = Conn::over(
            sc::Client::new(link("op"), Box::new(sim.clone())),
            "laser-1",
            sc::Lang::Es,
        );
        let e = c
            .json(
                "POST",
                "/api/v1/work/jobs",
                Some(&job_request("laser-1", "x", PROGRAM)),
            )
            .unwrap_err();
        assert!(e.text.contains("parada de emergencia"), "{}", e.text);
        assert!(!e.needs_login);
    }

    const PLATE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40mm" height="30mm" viewBox="0 0 40 30">
  <rect x="2" y="2" width="30" height="20" fill="none" stroke="#ff0000"/>
  <path d="M5,25 L20,25" fill="none" stroke="#0000ff"/>
  <path d="M1,1 L2,2" fill="none" stroke="#00ff00"/>
</svg>"##;

    fn plate_settings() -> Settings {
        let mut s = Settings::default();
        s.defaults.power_percent = 30.0;
        s.defaults.speed_mm_min = 900.0;
        s.layers.push((
            "#0000ff".to_string(),
            crate::vconfig::LayerParams {
                mode: LayerMode::Engrave,
                power_percent: 12.0,
                speed_mm_min: 3000.0,
                passes: 2,
                ..crate::vconfig::LayerParams::default()
            },
        ));
        s.layers.push((
            "#00ff00".to_string(),
            crate::vconfig::LayerParams {
                mode: LayerMode::Skip,
                ..crate::vconfig::LayerParams::default()
            },
        ));
        s
    }

    fn plate() -> Drawing {
        crate::svg::read_svg(PLATE.as_bytes(), &crate::vector::ReadOptions::default()).unwrap()
    }

    #[test]
    fn a_drawing_becomes_a_vector_job_with_one_operation_for_each_layer_and_no_skipped_layer() {
        let (job, notes) = vector_job(&plate(), &plate_settings()).unwrap();
        // the engraved layer would be filled with lines by the program of this tool, and the server does not do that
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("#0000ff") && notes[0].contains("hatch"));
        let layers: Vec<&str> = job.ops.iter().map(|o| o.layer.as_str()).collect();
        assert_eq!(layers.len(), 2, "{layers:?}");
        assert!(layers.contains(&"#ff0000") && layers.contains(&"#0000ff"));
        let blue = job.ops.iter().find(|o| o.layer == "#0000ff").unwrap();
        assert_eq!(
            (blue.mode, blue.power_pct, blue.speed_mm_min, blue.passes),
            ("engrave", 12.0, 3000.0, 2)
        );
        let red = job.ops.iter().find(|o| o.layer == "#ff0000").unwrap();
        assert_eq!((red.mode, red.power_pct, red.passes), ("cut", 30.0, 1));
        // the rectangle is a closed path of four corners; the line is open
        let rect = job.paths.iter().find(|p| p.layer == "#ff0000").unwrap();
        assert!(rect.closed && rect.points.len() >= 4);
        let line = job.paths.iter().find(|p| p.layer == "#0000ff").unwrap();
        assert!(!line.closed && line.points.len() == 2);
        // the machine has the y axis up and the lowest point of what is burnt at the origin: the line, the lowest, is at 0 and the rectangle starts 3 mm above it
        assert!((line.points[0].1 - 0.0).abs() < 1e-6, "{:?}", line.points);
        let low = rect.points.iter().map(|p| p.1).fold(f64::MAX, f64::min);
        assert!((low - 3.0).abs() < 1e-6, "{low}");
        assert!(!job.paths.iter().any(|p| p.layer == "#00ff00"));
        assert!(check_vector_before_send(&job, &plate_settings()).is_ok());
    }

    #[test]
    fn a_drawing_with_nothing_to_burn_or_a_layer_with_a_kerf_is_told() {
        let mut all_skipped = plate_settings();
        all_skipped.defaults.mode = LayerMode::Skip;
        all_skipped.layers.clear();
        let e = vector_job(&plate(), &all_skipped).unwrap_err();
        assert!(e.contains("nothing to cut or engrave"), "{e}");
        let mut kerf = plate_settings();
        kerf.defaults.kerf_mm = 0.2;
        kerf.defaults.tabs = 2;
        let (_, notes) = vector_job(&plate(), &kerf).unwrap();
        assert!(
            notes
                .iter()
                .any(|n| n.contains("#ff0000") && n.contains("kerf")),
            "{notes:?}"
        );
    }

    #[test]
    fn a_vector_job_is_checked_against_the_limits_of_the_machine_before_it_leaves() {
        let (job, _) = vector_job(&plate(), &plate_settings()).unwrap();
        let mut weak = plate_settings();
        weak.machine.max_power_percent = 20.0;
        let e = check_vector_before_send(&job, &weak).unwrap_err();
        assert!(
            e.contains("#ff0000") && e.contains("30 %") && e.contains("not sent"),
            "{e}"
        );
        let mut slow = plate_settings();
        slow.machine.max_speed_mm_min = 1000.0;
        let e = check_vector_before_send(&job, &slow).unwrap_err();
        assert!(e.contains("3000 mm/min"), "{e}");
        let mut small = plate_settings();
        small.machine.bed_mm = Some((10.0, 10.0));
        let e = check_vector_before_send(&job, &small).unwrap_err();
        assert!(e.contains("outside of the bed"), "{e}");
        let mut big = job.clone();
        big.paths[0].points = vec![(0.0, 0.0); MAX_VECTOR_POINTS + 1];
        assert!(check_vector_before_send(&big, &plate_settings()).is_err());
    }

    #[test]
    fn the_vector_request_names_the_machine_the_layers_and_the_points_and_escapes_the_names() {
        let job = VectorJob {
            paths: vec![VectorPath {
                layer: "a \"b\"".to_string(),
                points: vec![(0.0, 0.0), (10.5, -2.25), (3.0, 4.0)],
                closed: true,
            }],
            ops: vec![VectorOp {
                layer: "a \"b\"".to_string(),
                mode: "cut",
                power_pct: 40.0,
                speed_mm_min: 600.0,
                passes: 3,
                bridges: None,
                shape: None,
            }],
            laser_mode: LaserMode::Constant,
        };
        let v = Json::parse(&vector_request("laser-1", "plate", &job)).expect("JSON");
        assert_eq!(v.get("machine").and_then(Json::as_str), Some("laser-1"));
        assert_eq!(v.get("app").and_then(Json::as_str), Some(APP));
        let r = v.get("request").unwrap();
        assert_eq!(r.get("kind").and_then(Json::as_str), Some("vector"));
        let p = &r.get("paths").and_then(Json::as_array).unwrap()[0];
        assert_eq!(p.get("layer").and_then(Json::as_str), Some("a \"b\""));
        assert_eq!(p.get("closed").and_then(Json::as_bool), Some(true));
        let pts = p.get("points").and_then(Json::as_array).unwrap();
        assert_eq!(pts.len(), 3);
        assert_eq!(
            pts[1].as_array().unwrap(),
            [Json::Num(10.5), Json::Num(-2.25)]
        );
        let o = &r.get("operations").and_then(Json::as_array).unwrap()[0];
        assert_eq!(o.get("mode").and_then(Json::as_str), Some("cut"));
        assert_eq!(o.get("passes").and_then(Json::as_u64), Some(3));
        assert_eq!(o.get("speed"), Some(&Json::Num(600.0)));
    }

    #[test]
    fn a_vector_job_is_sent_followed_and_refused_when_the_machine_is_latched() {
        let sim = LaserSim::new("op", "adm");
        let (job, _) = vector_job(&plate(), &plate_settings()).unwrap();
        let mut c = conn(&sim, "op");
        let started = c.send_vector("plate", &job).unwrap();
        assert_eq!(started.state, "running");
        assert_eq!(started.total, job.points() as u64);
        let mut j = started;
        for _ in 0..4 {
            if j.finished() {
                break;
            }
            j = c.job(&j.id).unwrap();
        }
        assert_eq!(j.state, "done");
        // the body that left holds the layers
        let body = sim
            .bodies()
            .into_iter()
            .find(|b| b.contains("\"vector\""))
            .unwrap();
        assert!(body.contains("#ff0000") && body.contains("#0000ff"));
        // a job whose layer has no operation is refused by the server in words
        let mut bad = job.clone();
        bad.ops.truncate(1);
        let e = c.send_vector("bad", &bad).unwrap_err();
        assert!(!e.text.is_empty() && !e.needs_login, "{}", e.text);
        // a latched machine is not sent anything
        sim.latch();
        let before = sim.seen().len();
        let e = c.send_vector("again", &job).unwrap_err();
        assert!(e.text.contains("emergency stop"), "{}", e.text);
        assert_eq!(sim.seen().len(), before + 1, "only the machine was asked");
    }

    #[test]
    fn the_machine_says_whether_the_server_takes_bridges() {
        let sim = LaserSim::new("op", "adm");
        let mut c = conn(&sim, "op");
        assert!(!c.machine().unwrap().vector_bridges);
        sim.take_bridges();
        assert!(c.machine().unwrap().vector_bridges);
    }

    #[test]
    fn the_kerf_the_hatch_and_the_sub_layers_are_operations_and_members_of_the_job() {
        let s = crate::vconfig::parse(
            "[machine]\noverscan_mm = 2\n[defaults]\nkerf = 0.2\nkerf_side = auto\n\
             [layer #0000ff]\nmode = engrave\nhatch_angle = 45\nhatch_spacing = 0.5\n\
             [layer #ff0000]\npower = 20\n[sublayer #ff0000/outline]\npower = 10\n",
        )
        .unwrap();
        // a server that does not take the shape: the sub-layer goes as an operation, the kerf and the hatch do not, and a note says so
        let (job, notes) = vector_job(&plate(), &s).unwrap();
        assert!(asks_shape(&job, &s));
        let red = job.ops.iter().filter(|o| o.layer == "#ff0000").count();
        assert_eq!(red, 2);
        // engraving comes first
        assert_eq!(job.ops[0].mode, "engrave");
        assert!(job.ops.iter().all(|o| o.shape.is_none()));
        assert!(notes.iter().any(|n| n.contains("kerf")), "{notes:?}");
        let (job, notes) = vector_job_with(&plate(), &s, false, true).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        let body = vector_request("laser-1", "plate", &job);
        assert!(
            body.contains("\"kerf_mm\":0.2,\"kerf_side\":\"auto\""),
            "{body}"
        );
        assert!(body.contains("\"hatch_spacing_mm\":0.5,\"hatch_angle_deg\":45,\"hatch_cross\":false,\"overscan_mm\":2"), "{body}");
        let sim = LaserSim::new("op", "adm");
        let mut c = conn(&sim, "op");
        assert!(!c.machine().unwrap().vector_shape);
        sim.take_shape();
        assert!(c.machine().unwrap().vector_shape);
    }

    #[test]
    fn material_tests_are_kept_on_the_server_and_read_back() {
        let sim = LaserSim::new("op", "adm");
        let mut c = conn(&sim, "op");
        assert!(c.material_tests(None).unwrap().is_empty());
        let kept = c
            .add_material_test("{\"material\":\"birch\",\"thickness_mm\":3,\"kind\":\"cut\",\"power_pct\":35,\"speed_mm_min\":400,\"passes\":2}")
            .unwrap();
        assert_eq!(kept, "rc-1 birch 3 mm: cut, 35 %, 400 mm/min, x2");
        assert_eq!(c.material_tests(Some("birch")).unwrap(), vec![kept]);
        assert!(sim
            .seen()
            .contains(&"GET /api/v1/laser/material-tests?material=birch".to_string()));
        let before = sim.seen().len();
        assert!(c.add_material_test("[1]").is_err());
        assert_eq!(sim.seen().len(), before, "nothing was sent");
    }

    #[test]
    fn a_test_fire_is_checked_sent_once_and_refused_by_the_server_when_it_is_over_its_limit() {
        let s = Settings::default();
        assert!(check_test_fire(1.0, 0.1, &s).is_ok());
        for (p, secs) in [
            (0.0, 0.1),
            (-1.0, 0.1),
            (101.0, 0.1),
            (f64::NAN, 0.1),
            (1.0, 0.0),
            (1.0, 0.005),
            (1.0, 10.5),
            (1.0, f64::INFINITY),
        ] {
            assert!(check_test_fire(p, secs, &s).is_err(), "{p} {secs}");
        }
        let mut weak = Settings::default();
        weak.machine.max_power_percent = 5.0;
        let e = check_test_fire(6.0, 0.1, &weak).unwrap_err();
        assert!(e.contains("nothing is fired"), "{e}");
        let v = Json::parse(&test_fire_request(1.5, 0.25)).unwrap();
        assert_eq!(v.get("power_pct"), Some(&Json::Num(1.5)));
        assert_eq!(v.get("seconds"), Some(&Json::Num(0.25)));
        let sim = LaserSim::new("op", "adm");
        let mut c = conn(&sim, "op");
        let fired = c.test_fire(1.0, 0.2).unwrap();
        assert_eq!(
            fired,
            FireInfo {
                fired: true,
                power_pct: 1.0,
                seconds: 0.2
            }
        );
        assert_eq!(sim.fires(), vec![(1.0, 0.2)]);
        // above the limit of the machine of the server: refused in words, nothing fired
        let e = c.test_fire(5.0, 0.2).unwrap_err();
        assert!(!e.text.is_empty() && !e.needs_login);
        assert_eq!(sim.fires().len(), 1);
        // a latched machine refuses it, and so does a job that runs
        sim.latch();
        assert!(c
            .test_fire(1.0, 0.2)
            .unwrap_err()
            .text
            .contains("emergency stop"));
        assert_eq!(sim.fires().len(), 1);
        // the request is never repeated: one POST for each call
        let posts = sim
            .seen()
            .iter()
            .filter(|r| r.ends_with("/laser/test-fire"))
            .count();
        assert_eq!(posts, 3);
    }

    #[test]
    fn a_test_fire_is_refused_while_a_job_runs() {
        let sim = LaserSim::new("op", "adm");
        let mut c = conn(&sim, "op");
        let job = c.send("x", PROGRAM).unwrap();
        assert_eq!(job.state, "running");
        let e = c.test_fire(1.0, 0.1).unwrap_err();
        assert!(!e.text.is_empty());
        assert!(sim.fires().is_empty());
    }
}

#[cfg(test)]
mod authorization_tests {
    use super::sim::LaserSim;
    use super::*;

    /// The stand-in of the server as one whose jobs go to the real controller: a job has a hash, and it starts only after that hash is authorised. It can also lose the answer of the
    /// start and of everything that is asked after it.
    #[derive(Clone)]
    struct Real {
        sim: LaserSim,
        authorised: Arc<AtomicBool>,
        lose: bool,
        lost: Arc<AtomicBool>,
        asked: Arc<Mutex<Vec<String>>>,
    }

    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    impl sc::Transport for Real {
        fn send(&self, r: &sc::Request) -> Result<sc::Reply, sc::TransportError> {
            self.asked
                .lock()
                .unwrap()
                .push(format!("{} {}", r.method, r.path));
            if r.path.ends_with("/laser/test-fire") {
                return Ok(sc::Reply {
                    status: 422,
                    body: "{\"error\":\"bad_plugin_request\",\"detail\":\"a test fire goes as a job ({\\\"kind\\\": \\\"test_fire\\\"})\"}".to_string(),
                });
            }
            // the stand-in makes its jobs of a program only
            if r.body
                .as_deref()
                .is_some_and(|b| b.contains("\"test_fire\""))
            {
                let mut plain = r.clone();
                plain.body = Some(job_request("laser-1", "test fire", PROGRAM));
                return sc::Transport::send(self, &plain);
            }
            if r.path.ends_with("/authorize") {
                self.authorised.store(true, Ordering::SeqCst);
                return Ok(sc::Reply {
                    status: 200,
                    body: "{}".to_string(),
                });
            }
            let start = r.path.ends_with("/start");
            if start && !self.lose && !self.authorised.load(Ordering::SeqCst) {
                return Ok(sc::Reply {
                    status: 409,
                    body: "{\"error\":\"authorization_required\",\"detail\":\"\"}".to_string(),
                });
            }
            let mut reply = sc::Transport::send(&self.sim, r)?;
            if r.method == "POST" && r.path == "/api/v1/work/jobs" {
                reply.body =
                    reply
                        .body
                        .replacen('{', &format!("{{\"toolpath_sha256\":\"{HASH}\","), 1);
            }
            if self.lose && (start || self.lost.load(Ordering::SeqCst)) {
                self.lost.store(true, Ordering::SeqCst);
                return Ok(sc::Reply {
                    status: 500,
                    body: String::new(),
                });
            }
            Ok(reply)
        }
    }

    fn over(real: &Real) -> Conn {
        let mut link = sc::Settings::default();
        link.set("server_address", "10.0.0.2:18200").unwrap();
        link.set("server_token", "op").unwrap();
        link.set("server_machine", "laser-1").unwrap();
        link.set("server_retries", "0").unwrap();
        Conn::over(
            sc::Client::new(link, Box::new(real.clone())),
            "laser-1",
            sc::Lang::En,
        )
    }

    fn real(lose: bool) -> Real {
        Real {
            sim: LaserSim::new("op", "adm"),
            authorised: Arc::default(),
            lose,
            lost: Arc::default(),
            asked: Arc::default(),
        }
    }

    const PROGRAM: &str = "G21\nG90\nM4 S0\nG0 X0 Y0\nG1 X10 Y0 S300 F600\nS0\nM5\nM2\n";

    #[test]
    fn a_job_that_asks_for_an_authorization_starts_only_once_the_person_gives_it() {
        let real = real(false);
        let mut c = over(&real);
        assert!(c.send("a", PROGRAM).is_err());
        assert_eq!(c.asked_authorization(), Some(HASH));
        assert!(!real.authorised.load(Ordering::SeqCst));
        let mut c = over(&real);
        c.approve(HASH);
        assert_eq!(c.send("a", PROGRAM).unwrap().state, "running");
    }

    #[test]
    fn an_authorization_of_another_job_starts_nothing() {
        let real = real(false);
        let mut c = over(&real);
        c.approve(&"f".repeat(64));
        assert!(c.send("a", PROGRAM).is_err());
        let asked = real.asked.lock().unwrap().join("\n");
        assert!(
            !asked.contains("/start") && !asked.contains("/authorize"),
            "{asked}"
        );
    }

    #[test]
    fn a_test_fire_on_a_real_controller_goes_as_a_job_the_person_authorises() {
        let real = real(false);
        let mut c = over(&real);
        let why = c.test_fire(1.0, 0.1).unwrap_err();
        assert!(why.wants_test_fire_job(), "{}", why.text);
        assert!(c.test_fire_job(1.0, 0.1).is_err());
        assert_eq!(c.asked_authorization(), Some(HASH));
        let mut c = over(&real);
        c.approve(HASH);
        assert_eq!(c.test_fire_job(1.0, 0.1).unwrap().state, "running");
    }

    #[test]
    fn a_start_whose_answer_is_lost_says_that_the_job_may_be_running() {
        let real = real(true);
        let why = over(&real).send("a", PROGRAM).unwrap_err().text;
        assert!(
            why.contains("MAY BE RUNNING") && why.contains("w-"),
            "{why}"
        );
    }

    #[test]
    fn a_vector_job_keeps_the_power_of_an_object_that_has_its_own() {
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"50mm\" height=\"50mm\" viewBox=\"0 0 50 50\"><rect id=\"small\" x=\"1\" y=\"1\" width=\"10\" height=\"10\" stroke=\"#000000\" fill=\"none\"/></svg>";
        let drawing = crate::svg::read_svg(svg.as_bytes(), &Default::default()).unwrap();
        let mut s = Settings::default();
        s.defaults.mode = LayerMode::Cut;
        s.defaults.power_percent = 80.0;
        s.objects.overrides.push(crate::objects::ObjectOverride {
            id: drawing.shapes[0].id.clone(),
            power_percent: Some(10.0),
            speed_mm_min: None,
            passes: None,
            mode: None,
            layer: None,
        });
        let (job, _) = vector_job(&drawing, &s).unwrap();
        assert_eq!(job.ops.len(), 1);
        assert_eq!(job.ops[0].power_pct, 10.0);
        assert_eq!(job.paths[0].layer, job.ops[0].layer);
    }
}
