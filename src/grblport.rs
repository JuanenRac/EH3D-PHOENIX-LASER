// =============================================================================
// EH3D-PHOENIX-LASER - src/grblport.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - reading and writing the settings of a GRBL controller through its port.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! The settings of a GRBL controller (`$$`) can be read from a port and a few of them written (`$32=1` turns the laser mode on). The port is a [`Link`]: the controller in memory of the tests
//! ([`SimGrbl`]), a TCP connection to a controller that has a network port ([`TcpLink`]) and, only in a build with the feature `serial`, a serial port ([`serial`]). The protocol of the two real
//! ones is the same ([`StreamLink`]): the question of the state is the single byte `?` with no end of line (GRBL answers a `?` that ends a line with a status and an `ok` for the empty line, and
//! that `ok` would end the next answer before it starts), and the banner and the messages that a controller says on its own are passed over.
//!
//! The only lines that ever leave are `$$` (the list), `?` (the state) and `$N=V` (one setting): nothing here sends a G-code line, a unlock, a homing, a reset or a restore of the defaults,
//! and every line is checked in one place before it goes. Nothing is written without being asked for twice (`confirm.write`), a setting that decides the beam or the motion needs a third
//! confirmation (`confirm.dangerous`), the controller has to say that it is idle, the laser mode can only be 0 or 1, the least power cannot be over the full power, and what was written is
//! read back from the controller and compared: a controller that says `ok` and does not keep the value is an error. Nothing of this was tried on a real controller.

use crate::grblset::{self, Dump, Weight};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

/// The error of a write that the controller did not keep.
pub const CODE_VERIFY: &str = "PHOENIX-LASER-GRBL-VERIFY";
/// The most settings one write changes.
pub const MAX_CHANGES: usize = 32;
/// The most lines an answer may have before it is given up.
pub const MAX_ANSWER_LINES: usize = 600;
/// The most bytes a line of an answer may have.
pub const MAX_LINE_BYTES: u64 = 256;
/// The highest number of a setting that can be written.
pub const MAX_NUMBER: u32 = 255;

/// A way to the controller: one line goes, and the lines that answer it come back.
pub trait Link {
    /// Sends one line. For `$$` and `$N=V` the answer ends with `ok` or `error:N`; for `?` it is the line of the state (`<Idle|...>`).
    fn exchange(&mut self, line: &str) -> Result<Vec<String>, String>;
}

/// The text of a value as it is sent: a whole number without decimals, otherwise at most six decimals, never an exponent.
pub fn value_text(v: f64) -> Result<String, String> {
    if !v.is_finite() || v.abs() >= 1e9 {
        return Err(format!("{v} is not a value that a setting takes"));
    }
    if v.fract() == 0.0 {
        return Ok(format!("{}", v as i64));
    }
    let t = format!("{v:.6}");
    Ok(t.trim_end_matches('0').trim_end_matches('.').to_string())
}

/// The line that writes one setting.
pub fn write_line(number: u32, value: f64) -> Result<String, String> {
    if number > MAX_NUMBER {
        return Err(format!("${number} is not a setting that can be written"));
    }
    Ok(format!("${number}={}", value_text(value)?))
}

/// Whether a line is one of the three forms that may go to a controller.
pub fn allowed(line: &str) -> bool {
    if line == "$$" || line == "?" {
        return true;
    }
    let Some((n, v)) = line.strip_prefix('$').and_then(|r| r.split_once('=')) else {
        return false;
    };
    n.parse::<u32>().is_ok_and(|n| n <= MAX_NUMBER)
        && !v.is_empty()
        && v.len() <= 16
        && v.chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == '-')
        && v.parse::<f64>().is_ok_and(f64::is_finite)
}

/// What the person has agreed to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Confirm {
    /// A write was asked for knowingly.
    pub write: bool,
    /// A setting of the beam or of the motion may be changed.
    pub dangerous: bool,
}

/// One setting to be written.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Planned {
    pub number: u32,
    pub from: Option<f64>,
    pub to: f64,
    pub weight: Weight,
}

/// What a write did.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub changed: Vec<Planned>,
    /// Settings that were asked for and already had the value.
    pub unchanged: Vec<u32>,
}

/// What each setting would become, and which settings are already as asked. A number given twice, a value that cannot be sent and too many settings are errors.
pub fn plan(before: &Dump, wanted: &[(u32, f64)]) -> Result<(Vec<Planned>, Vec<u32>), String> {
    if wanted.is_empty() {
        return Err("no setting was asked for".to_string());
    }
    if wanted.len() > MAX_CHANGES {
        return Err(format!(
            "{} settings were asked for: at most {MAX_CHANGES} go at once",
            wanted.len()
        ));
    }
    let (mut changed, mut unchanged) = (Vec::new(), Vec::new());
    for (i, (number, value)) in wanted.iter().enumerate() {
        write_line(*number, *value)?;
        if wanted[..i].iter().any(|(n, _)| n == number) {
            return Err(format!("${number} is asked for twice"));
        }
        if before.get(*number) == Some(*value) {
            unchanged.push(*number);
        } else {
            changed.push(Planned {
                number: *number,
                from: before.get(*number),
                to: *value,
                weight: grblset::weight(*number),
            });
        }
    }
    Ok((changed, unchanged))
}

/// The settings of the beam as they would be after the write: the laser mode is 0 or 1, the full power is more than 0 and the least power is not over it.
fn check_beam(before: &Dump, wanted: &[(u32, f64)]) -> Result<(), String> {
    let get = |n: u32| {
        wanted
            .iter()
            .find(|(k, _)| *k == n)
            .map(|(_, v)| *v)
            .or_else(|| before.get(n))
    };
    if let Some(mode) = wanted.iter().find(|(n, _)| *n == 32).map(|(_, v)| *v) {
        if mode != 0.0 && mode != 1.0 {
            return Err(format!("$32 is the laser mode: it is 0 or 1, not {mode}"));
        }
    }
    if wanted.iter().any(|(n, _)| *n == 30 || *n == 31) {
        let (full, least) = (get(30), get(31));
        if full.is_some_and(|f| f <= 0.0) {
            return Err("$30 is the full power: it is more than 0".to_string());
        }
        if least.is_some_and(|l| l < 0.0) {
            return Err("$31 is the least power: it is not below 0".to_string());
        }
        if let (Some(full), Some(least)) = (full, least) {
            if least > full {
                return Err(format!(
                    "$31 (the least power, {least}) is over $30 (the full power, {full})"
                ));
            }
        }
    }
    Ok(())
}

/// A conversation with a controller.
pub struct Session<L: Link> {
    link: L,
}

impl<L: Link> Session<L> {
    pub fn new(link: L) -> Session<L> {
        Session { link }
    }

    pub fn into_link(self) -> L {
        self.link
    }

    fn send(&mut self, line: &str) -> Result<Vec<String>, String> {
        if !allowed(line) {
            return Err(format!(
                "{line:?} is not a line that this program sends to a controller"
            ));
        }
        self.link.exchange(line)
    }

    /// The lines of an answer that ends in `ok`, without the `ok`; an `error:N` or an answer that does not end is an error.
    fn answered(lines: Vec<String>) -> Result<Vec<String>, String> {
        match lines.last().map(|l| l.trim()) {
            Some("ok") => Ok(lines[..lines.len() - 1].to_vec()),
            Some(e) if e.starts_with("error:") => Err(format!("the controller refused: {e}")),
            _ => Err("the controller did not end its answer with ok".to_string()),
        }
    }

    /// The state the controller says it is in (`Idle`, `Run`, `Hold`, `Alarm`...).
    pub fn state(&mut self) -> Result<String, String> {
        let lines = self.send("?")?;
        lines
            .iter()
            .find_map(|l| l.trim().strip_prefix('<'))
            .map(|r| {
                r.split(['|', '>'])
                    .next()
                    .unwrap_or("")
                    .split(':')
                    .next()
                    .unwrap_or("")
                    .to_string()
            })
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "the controller did not say its state".to_string())
    }

    /// The settings the controller lists (`$$`).
    pub fn read(&mut self) -> Result<Dump, String> {
        let lines = Session::<L>::answered(self.send("$$")?)?;
        grblset::parse(&lines.join("\n"))
    }

    /// Writes the settings asked for, after the two confirmations and the checks above, and reads them back. The controller has to be idle; a refusal of the controller stops the write
    /// where it is and says how many were written; a value that is not kept is [`CODE_VERIFY`].
    pub fn write(&mut self, wanted: &[(u32, f64)], confirm: Confirm) -> Result<Written, String> {
        if !confirm.write {
            return Err(
                "a write changes the controller: it is asked for twice, with --confirm-write"
                    .to_string(),
            );
        }
        // the checks below judge the values as they are sent: a value that the line cuts to six decimals (1e-7 is sent as 0) is judged as the 0 that the controller would be given
        let wanted: Vec<(u32, f64)> = wanted
            .iter()
            .map(|&(n, v)| {
                let sent = value_text(v)?;
                sent.parse::<f64>()
                    .map(|v| (n, v))
                    .map_err(|e| format!("{sent}: {e}"))
            })
            .collect::<Result<_, String>>()?;
        let wanted = &wanted[..];
        let state = self.state()?;
        if state != "Idle" {
            return Err(format!(
                "the controller is {state}, not Idle: nothing is written while it runs, holds or is in alarm"
            ));
        }
        let before = self.read()?;
        let (changed, unchanged) = plan(&before, wanted)?;
        check_beam(&before, wanted)?;
        let serious: Vec<String> = changed
            .iter()
            .filter(|p| p.weight != Weight::Other)
            .map(|p| format!("${}", p.number))
            .collect();
        if !serious.is_empty() && !confirm.dangerous {
            return Err(format!(
                "{} decide the beam or the motion: they are written only with --confirm-dangerous",
                serious.join(", ")
            ));
        }
        for (done, p) in changed.iter().enumerate() {
            let line = write_line(p.number, p.to)?;
            let sent = self.send(&line).and_then(Session::<L>::answered);
            if let Err(e) = sent {
                return Err(format!(
                    "{e} (${} was not written; {done} of {} settings were written before it)",
                    p.number,
                    changed.len()
                ));
            }
        }
        if !changed.is_empty() {
            let after = self.read()?;
            for p in &changed {
                let got = after.get(p.number);
                let kept = got.is_some_and(|g| (g - p.to).abs() <= 1e-6 * p.to.abs().max(1.0));
                if !kept {
                    return Err(format!(
                        "{CODE_VERIFY}: ${} was written as {} and the controller lists {}",
                        p.number,
                        p.to,
                        got.map_or_else(|| "nothing".to_string(), |g| g.to_string())
                    ));
                }
            }
        }
        Ok(Written { changed, unchanged })
    }

    /// Turns the laser mode (`$32`) on or off.
    pub fn laser_mode(&mut self, on: bool, confirm: Confirm) -> Result<Written, String> {
        self.write(&[(32, if on { 1.0 } else { 0.0 })], confirm)
    }
}

/// A controller in memory, for the tests and for trying the commands: it keeps its settings, answers the three lines and can be made to misbehave. The values it starts with are made up.
#[derive(Debug, Clone)]
pub struct SimGrbl {
    pub settings: BTreeMap<u32, f64>,
    pub state: String,
    /// Every line it was sent.
    pub seen: Vec<String>,
    /// It answers `ok` to a write and keeps nothing.
    pub ignore_writes: bool,
    /// It refuses the writes after this many have been taken.
    pub refuse_after: Option<usize>,
    /// It answers nothing.
    pub silent: bool,
    writes: usize,
}

impl Default for SimGrbl {
    fn default() -> Self {
        SimGrbl::new()
    }
}

impl SimGrbl {
    /// A controller idle, with the laser mode off and a few made-up settings.
    pub fn new() -> SimGrbl {
        let settings = [
            (20, 0.0),
            (21, 0.0),
            (22, 0.0),
            (30, 1000.0),
            (31, 0.0),
            (32, 0.0),
            (110, 6000.0),
            (111, 6000.0),
            (120, 500.0),
            (121, 500.0),
            (130, 400.0),
            (131, 300.0),
        ]
        .into_iter()
        .collect();
        SimGrbl {
            settings,
            state: "Idle".to_string(),
            seen: Vec::new(),
            ignore_writes: false,
            refuse_after: None,
            silent: false,
            writes: 0,
        }
    }
}

impl Link for SimGrbl {
    fn exchange(&mut self, line: &str) -> Result<Vec<String>, String> {
        self.seen.push(line.to_string());
        if self.silent {
            return Err("the controller did not answer".to_string());
        }
        if line == "?" {
            return Ok(vec![format!(
                "<{}|MPos:0.000,0.000,0.000|FS:0,0>",
                self.state
            )]);
        }
        if line == "$$" {
            let mut out: Vec<String> = self
                .settings
                .iter()
                .map(|(n, v)| format!("${n}={v}"))
                .collect();
            out.push("ok".to_string());
            return Ok(out);
        }
        let Some((n, v)) = line.strip_prefix('$').and_then(|r| r.split_once('=')) else {
            return Ok(vec!["error:1".to_string()]);
        };
        let (Ok(n), Ok(v)) = (n.parse::<u32>(), v.parse::<f64>()) else {
            return Ok(vec!["error:3".to_string()]);
        };
        if self.refuse_after.is_some_and(|k| self.writes >= k)
            || !self.settings.contains_key(&n)
            || (n == 32 && v != 0.0 && v != 1.0)
        {
            return Ok(vec!["error:3".to_string()]);
        }
        self.writes += 1;
        if !self.ignore_writes {
            self.settings.insert(n, v);
        }
        Ok(vec!["ok".to_string()])
    }
}

/// A controller behind a stream of bytes (a network port or a serial port) whose reads give up after a while.
pub struct StreamLink<S: Read + Write> {
    reader: BufReader<S>,
    /// The longest a whole answer may take.
    limit: Duration,
}

impl<S: Read + Write> StreamLink<S> {
    /// A link over a stream that already has its own time limit on every read and write; `timeout` also holds each whole answer.
    pub fn over(stream: S, timeout: Duration) -> StreamLink<S> {
        StreamLink {
            reader: BufReader::new(stream),
            limit: timeout,
        }
    }

    /// One line of the answer, without its end, never longer than [`MAX_LINE_BYTES`] and never waited for past `limit` from `started`:
    /// the time limit of a read starts again with every byte, so a peer that drips its answer would hold the call for as long as it wants.
    fn line(&mut self, started: Instant) -> Result<String, String> {
        let mut bytes = Vec::new();
        loop {
            if started.elapsed() > self.limit {
                return Err("the controller did not answer in time".to_string());
            }
            let piece = match self.reader.fill_buf() {
                Ok(piece) => piece,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(format!("the controller did not answer in time: {e}")),
            };
            if piece.is_empty() {
                return Err("the controller closed the connection".to_string());
            }
            let end = piece.iter().position(|b| *b == b'\n');
            let take = end.map_or(piece.len(), |i| i + 1);
            if (bytes.len() + take) as u64 > MAX_LINE_BYTES {
                return Err("a line of the answer of the controller is too long".to_string());
            }
            bytes.extend_from_slice(&piece[..take]);
            self.reader.consume(take);
            if end.is_some() {
                return Ok(String::from_utf8_lossy(&bytes).trim().to_string());
            }
        }
    }
}

impl<S: Read + Write> Link for StreamLink<S> {
    fn exchange(&mut self, line: &str) -> Result<Vec<String>, String> {
        let state = line == "?";
        let sent = if state {
            line.to_string()
        } else {
            format!("{line}\n")
        };
        {
            let stream = self.reader.get_mut();
            stream
                .write_all(sent.as_bytes())
                .and_then(|()| stream.flush())
                .map_err(|e| format!("the controller could not be written to: {e}"))?;
        }
        let started = Instant::now();
        let mut out = Vec::new();
        for _ in 0..MAX_ANSWER_LINES {
            let l = self.line(started)?;
            // the banner of a start and the messages that the controller says on its own are no part of an answer
            if l.is_empty() || l.starts_with("Grbl ") || l.starts_with('[') {
                continue;
            }
            let status = l.starts_with('<');
            if state {
                if status {
                    out.push(l);
                    return Ok(out);
                }
                continue;
            }
            if status {
                continue;
            }
            let ends = l == "ok" || l.starts_with("error:");
            out.push(l);
            if ends {
                return Ok(out);
            }
        }
        Err("the answer of the controller is too long".to_string())
    }
}

/// A controller with a network port, reached over TCP with a time limit on every read and write.
pub type TcpLink = StreamLink<TcpStream>;

impl StreamLink<TcpStream> {
    /// Connects to `host:port`; the time limit holds the connection and every answer.
    pub fn connect(address: &str, timeout: Duration) -> Result<TcpLink, String> {
        let addr = address
            .to_socket_addrs()
            .map_err(|e| format!("{address}: {e}"))?
            .next()
            .ok_or_else(|| format!("{address}: no address"))?;
        let stream =
            TcpStream::connect_timeout(&addr, timeout).map_err(|e| format!("{address}: {e}"))?;
        stream
            .set_read_timeout(Some(timeout))
            .and_then(|()| stream.set_write_timeout(Some(timeout)))
            .map_err(|e| format!("{address}: {e}"))?;
        Ok(StreamLink::over(stream, timeout))
    }
}

/// The serial port of a controller. Only in a build with the feature `serial`; the command line also asks for `[grbl] serial = on` and for `--confirm-open`.
#[cfg(feature = "serial")]
pub mod serial {
    use super::StreamLink;
    use serialport::{ClearBuffer, SerialPort};
    use std::time::Duration;

    /// A controller on a serial port.
    pub type SerialLink = StreamLink<Box<dyn SerialPort>>;

    /// Opens a serial port at 8 data bits, no parity and one stop bit. Many GRBL boards restart when their port is opened, so the call waits `settle` for the controller to come back and
    /// throws away what it said meanwhile. Nothing is sent by opening.
    pub fn open(
        port: &str,
        baud: u32,
        timeout: Duration,
        settle: Duration,
    ) -> Result<SerialLink, String> {
        let opened = serialport::new(port, baud)
            .timeout(timeout)
            .open()
            .map_err(|e| format!("{port}: the serial port could not be opened: {e}"))?;
        std::thread::sleep(settle);
        opened
            .clear(ClearBuffer::Input)
            .map_err(|e| format!("{port}: {e}"))?;
        Ok(StreamLink::over(opened, timeout))
    }

    /// The names of the serial ports the system lists. No port is opened.
    pub fn ports() -> Result<Vec<String>, String> {
        let list = serialport::available_ports()
            .map_err(|e| format!("the serial ports could not be listed: {e}"))?;
        Ok(list.into_iter().map(|p| p.port_name).collect())
    }
}

#[cfg(test)]
mod deadline_tests {
    use super::*;

    /// A peer that sends one byte of a line that never ends, a little before the time limit of each read.
    struct Drip;

    impl Read for Drip {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            std::thread::sleep(Duration::from_millis(20));
            out[0] = b'a';
            Ok(1)
        }
    }

    impl Write for Drip {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            Ok(data.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn an_answer_that_drips_byte_by_byte_ends_at_the_time_limit() {
        let mut link = StreamLink::over(Drip, Duration::from_millis(200));
        let started = Instant::now();
        let e = link.exchange("$$").unwrap_err();
        assert!(e.contains("did not answer in time"), "{e}");
        assert!(started.elapsed() < Duration::from_secs(3));
    }
}
