// =============================================================================
// EH3D-PHOENIX-LASER - tests/grblport.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The settings of a GRBL controller read and written through a port, on a controller in memory and on a stand-in with a TCP port on the loopback address: only three kinds of line ever
//! leave, nothing is written without the confirmations, the controller has to be idle, the laser mode is 0 or 1, and what is written is read back and compared. Nothing was tried on a
//! real controller.

use eh3d_phoenix_laser::grblport::{
    allowed, plan, value_text, write_line, Confirm, Link, Session, SimGrbl, StreamLink, TcpLink,
    CODE_VERIFY,
};
use eh3d_phoenix_laser::grblset::Dump;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::time::Duration;

const BOTH: Confirm = Confirm {
    write: true,
    dangerous: true,
};

fn sent(s: Session<SimGrbl>) -> Vec<String> {
    s.into_link().seen
}

#[test]
fn only_the_list_the_state_and_one_setting_may_be_sent() {
    for good in ["$$", "?", "$32=1", "$120=10.5", "$31=0", "$132=-1"] {
        assert!(allowed(good), "{good}");
    }
    for bad in [
        "$H",
        "$X",
        "$RST=*",
        "$N0=G54",
        "G1 X1",
        "M3 S1000",
        "$32",
        "$32=",
        "$=1",
        "$32=1e3",
        "~",
        "!",
        "\u{18}",
        "$$\n$H",
        "$32=1\n$H",
        "$300=1",
        "$32=NaN",
        "$32=1 ",
        " $32=1",
        "$ 32=1",
        "$32=99999999999999999",
    ] {
        assert!(!allowed(bad), "{bad:?}");
    }
    assert_eq!(write_line(32, 1.0).unwrap(), "$32=1");
    assert_eq!(write_line(120, 0.5).unwrap(), "$120=0.5");
    assert!(write_line(256, 1.0).is_err());
    assert!(write_line(32, f64::NAN).is_err());
    assert_eq!(value_text(0.002).unwrap(), "0.002");
    assert_eq!(value_text(-3.0).unwrap(), "-3");
    assert!(value_text(1e9).is_err() && value_text(f64::INFINITY).is_err());
}

#[test]
fn the_settings_are_read_from_the_list() {
    let mut s = Session::new(SimGrbl::new());
    let dump = s.read().unwrap();
    assert_eq!(dump.get(32), Some(0.0));
    assert_eq!(dump.get(30), Some(1000.0));
    assert_eq!(s.state().unwrap(), "Idle");
    assert_eq!(sent(s), ["$$", "?"]);
}

#[test]
fn nothing_is_written_without_the_confirmations_and_nothing_leaves_when_one_is_missing() {
    let mut s = Session::new(SimGrbl::new());
    let e = s.laser_mode(true, Confirm::default()).unwrap_err();
    assert!(e.contains("--confirm-write"), "{e}");
    let e = s
        .laser_mode(
            true,
            Confirm {
                write: true,
                dangerous: false,
            },
        )
        .unwrap_err();
    assert!(
        e.contains("$32") && e.contains("--confirm-dangerous"),
        "{e}"
    );
    let e = s
        .write(
            &[(32, 1.0)],
            Confirm {
                write: false,
                dangerous: true,
            },
        )
        .unwrap_err();
    assert!(e.contains("--confirm-write"), "{e}");
    let seen = sent(s);
    assert!(seen.iter().all(|l| !l.contains('=')), "{seen:?}");
}

#[test]
fn the_laser_mode_is_turned_on_and_read_back() {
    let mut s = Session::new(SimGrbl::new());
    let done = s.laser_mode(true, BOTH).unwrap();
    assert_eq!(done.changed.len(), 1);
    assert_eq!(
        (
            done.changed[0].number,
            done.changed[0].from,
            done.changed[0].to
        ),
        (32, Some(0.0), 1.0)
    );
    assert_eq!(s.read().unwrap().get(32), Some(1.0));
    // already on: nothing is written again
    let again = s.laser_mode(true, BOTH).unwrap();
    assert!(again.changed.is_empty() && again.unchanged == [32]);
    let off = s.laser_mode(false, BOTH).unwrap();
    assert_eq!(off.changed.len(), 1);
    let seen = sent(s);
    assert_eq!(
        seen.iter().filter(|l| l.contains('=')).count(),
        2,
        "{seen:?}"
    );
    assert!(seen.iter().all(|l| allowed(l)), "{seen:?}");
}

#[test]
fn a_controller_that_is_not_idle_is_not_written() {
    for state in ["Run", "Hold", "Alarm", "Door", "Check", "Home", "Jog"] {
        let mut sim = SimGrbl::new();
        sim.state = state.to_string();
        let mut s = Session::new(sim);
        let e = s.laser_mode(true, BOTH).unwrap_err();
        assert!(e.contains(state) && e.contains("Idle"), "{e}");
        assert!(sent(s).iter().all(|l| !l.contains('=')), "{state}");
    }
}

#[test]
fn a_value_the_controller_does_not_keep_is_an_error_with_its_code() {
    let mut sim = SimGrbl::new();
    sim.ignore_writes = true;
    let mut s = Session::new(sim);
    let e = s.laser_mode(true, BOTH).unwrap_err();
    assert!(e.starts_with(CODE_VERIFY), "{e}");
}

#[test]
fn a_refusal_of_the_controller_stops_the_write_and_says_how_far_it_got() {
    let mut sim = SimGrbl::new();
    sim.refuse_after = Some(1);
    let mut s = Session::new(sim);
    let e = s
        .write(&[(120, 400.0), (121, 400.0), (110, 5000.0)], BOTH)
        .unwrap_err();
    assert!(e.contains("refused") && e.contains("1 of 3"), "{e}");
    let link = s.into_link();
    assert_eq!(link.settings[&120], 400.0);
    assert_eq!(link.settings[&121], 500.0);
    // a setting the controller does not have
    let mut s = Session::new(SimGrbl::new());
    let e = s.write(&[(250, 1.0)], BOTH).unwrap_err();
    assert!(e.contains("refused"), "{e}");
    // a controller that does not answer
    let mut sim = SimGrbl::new();
    sim.silent = true;
    assert!(Session::new(sim).read().is_err());
}

#[test]
fn the_settings_of_the_beam_are_held_to_what_makes_sense_before_anything_is_sent() {
    for (wanted, why) in [
        (vec![(32u32, 2.0)], "laser mode"),
        (vec![(32, -1.0)], "laser mode"),
        (vec![(30, 0.0)], "full power"),
        (vec![(31, 2000.0)], "over $30"),
        (vec![(30, 100.0), (31, 500.0)], "over $30"),
        (vec![(31, -1.0)], "least power"),
    ] {
        let mut s = Session::new(SimGrbl::new());
        let e = s.write(&wanted, BOTH).unwrap_err();
        assert!(e.contains(why), "{wanted:?}: {e}");
        assert!(sent(s).iter().all(|l| !l.contains('=')), "{wanted:?}");
    }
    // a consistent change of both goes through
    let mut s = Session::new(SimGrbl::new());
    assert_eq!(
        s.write(&[(30, 255.0), (31, 10.0)], BOTH)
            .unwrap()
            .changed
            .len(),
        2
    );
}

#[test]
fn a_plan_names_what_changes_and_refuses_what_cannot_be_asked() {
    let dump = eh3d_phoenix_laser::grblset::parse("$30=1000\n$32=0\n").unwrap();
    let (changed, same) = plan(&dump, &[(32, 1.0), (30, 1000.0)]).unwrap();
    assert_eq!((changed.len(), same.as_slice()), (1, &[30][..]));
    assert!(plan(&dump, &[]).is_err());
    assert!(plan(&dump, &[(32, 1.0), (32, 1.0)]).is_err());
    assert!(plan(&dump, &[(1000, 1.0)]).is_err());
    let many: Vec<(u32, f64)> = (0..33).map(|n| (n, 1.0)).collect();
    assert!(plan(&dump, &many).is_err());
    let _ = Dump::default();
}

/// A controller with a network port on the loopback address that answers the three lines and keeps its settings.
fn stand_in() -> (String, std::thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let handle = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);
        let mut mode = 0;
        let mut seen = Vec::new();
        loop {
            // the question of the state is one byte with no end of line
            let line = match reader.fill_buf() {
                Ok([b'?', ..]) => {
                    reader.consume(1);
                    "?".to_string()
                }
                Ok([]) | Err(_) => return seen,
                Ok(_) => {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 {
                        return seen;
                    }
                    line.trim().to_string()
                }
            };
            seen.push(line.clone());
            let answer = match line.as_str() {
                "?" => "<Idle|MPos:0.000,0.000,0.000|FS:0,0>\n".to_string(),
                "$$" => format!("$30=1000\n$31=0\n$32={mode}\nok\n"),
                "$32=1" => {
                    mode = 1;
                    "ok\n".to_string()
                }
                _ => "error:3\n".to_string(),
            };
            if writer.write_all(answer.as_bytes()).is_err() {
                return seen;
            }
        }
    });
    (address, handle)
}

#[test]
fn a_controller_with_a_network_port_is_read_and_its_laser_mode_turned_on() {
    let (address, handle) = stand_in();
    let link = TcpLink::connect(&address, Duration::from_secs(5)).unwrap();
    let mut s = Session::new(link);
    assert_eq!(s.read().unwrap().get(32), Some(0.0));
    s.laser_mode(true, BOTH).unwrap();
    assert_eq!(s.read().unwrap().get(32), Some(1.0));
    drop(s);
    let seen = handle.join().unwrap();
    assert!(seen.iter().all(|l| allowed(l)), "{seen:?}");
    assert!(seen.contains(&"$32=1".to_string()));
}

fn grbl(args: &[&str]) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_phoenix-laser"))
        .env("EH3D_KEYCHAIN", "off")
        .arg("grbl")
        .args(args)
        .output()
        .unwrap()
}

fn said(o: &std::process::Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

fn complained(o: &std::process::Output) -> String {
    String::from_utf8_lossy(&o.stderr).to_string()
}

#[test]
fn the_command_reads_and_writes_on_a_controller_in_memory_and_asks_for_every_confirmation() {
    let o = grbl(&["read", "--simulator"]);
    assert!(o.status.success(), "{}", complained(&o));
    let text = said(&o);
    assert!(
        text.contains("simulator in memory")
            && text.contains("state: Idle")
            && text.contains("$32=0"),
        "{text}"
    );
    // a write is asked for twice, and the beam a third time
    let o = grbl(&["laser-mode", "on", "--simulator"]);
    assert!(
        !o.status.success() && complained(&o).contains("--confirm-write"),
        "{}",
        complained(&o)
    );
    let o = grbl(&["laser-mode", "on", "--simulator", "--confirm-write"]);
    assert!(
        !o.status.success() && complained(&o).contains("--confirm-dangerous"),
        "{}",
        complained(&o)
    );
    let o = grbl(&[
        "laser-mode",
        "on",
        "--simulator",
        "--confirm-write",
        "--confirm-dangerous",
    ]);
    assert!(o.status.success(), "{}", complained(&o));
    assert!(
        said(&o).contains("$32: 0 -> 1") && said(&o).contains("1 setting(s) written and read back"),
        "{}",
        said(&o)
    );
    let o = grbl(&[
        "write",
        "--simulator",
        "--set",
        "120=400",
        "--set",
        "$121=400",
        "--confirm-write",
        "--confirm-dangerous",
    ]);
    assert!(o.status.success(), "{}", complained(&o));
    assert!(said(&o).contains("2 setting(s) written"), "{}", said(&o));
    // a setting that is already as asked is not written again
    let o = grbl(&[
        "laser-mode",
        "off",
        "--simulator",
        "--confirm-write",
        "--confirm-dangerous",
    ]);
    assert!(
        o.status.success() && said(&o).contains("already as asked"),
        "{}",
        said(&o)
    );
    // what makes no sense is refused before anything is asked of a controller
    for args in [
        vec!["write", "--simulator", "--confirm-write"],
        vec!["write", "--simulator", "--set", "x", "--confirm-write"],
        vec!["write", "--simulator", "--set", "a=1", "--confirm-write"],
        vec![
            "write",
            "--simulator",
            "--set",
            "32=2",
            "--confirm-write",
            "--confirm-dangerous",
        ],
        vec![
            "write",
            "--simulator",
            "--set",
            "250=1",
            "--confirm-write",
            "--confirm-dangerous",
        ],
        vec![
            "write",
            "--simulator",
            "--set",
            "31=2000",
            "--confirm-write",
            "--confirm-dangerous",
        ],
        vec!["read"],
        vec!["read", "--simulator", "--address", "127.0.0.1:9"],
        vec!["read", "--simulator", "--confirm-write"],
        vec!["read", "--simulator", "--set", "32=1"],
        vec!["laser-mode", "--simulator"],
        vec!["laser-mode", "maybe", "--simulator"],
        vec!["send", "--simulator"],
        vec!["read", "--simulator", "--timeout", "0"],
        vec!["write", "--simulator", "--save", "x.txt", "--set", "32=1"],
    ] {
        let o = grbl(&args);
        assert!(!o.status.success(), "{args:?}");
    }
}

#[test]
fn the_listing_of_a_controller_is_kept_in_a_file_that_the_program_reads_back() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("grbl_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("listing.txt");
    let o = grbl(&["read", "--simulator", "--save", file.to_str().unwrap()]);
    assert!(o.status.success(), "{}", complained(&o));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("$30=1000") && text.contains("$32=0"),
        "{text}"
    );
    // what was saved is what the program reads back as a listing
    assert!(eh3d_phoenix_laser::grblset::parse(&text).is_ok());
}

#[test]
fn the_command_reaches_a_controller_with_a_network_port() {
    let (address, handle) = stand_in();
    let o = grbl(&[
        "laser-mode",
        "on",
        "--address",
        &address,
        "--confirm-write",
        "--confirm-dangerous",
    ]);
    assert!(o.status.success(), "{} {}", said(&o), complained(&o));
    assert!(
        said(&o).contains(&format!("controller at {address}")),
        "{}",
        said(&o)
    );
    let seen = handle.join().unwrap();
    assert!(seen.contains(&"$32=1".to_string()), "{seen:?}");
    assert!(seen.iter().all(|l| allowed(l)), "{seen:?}");
    // nobody there: an error after the limit, not a hang
    let o = grbl(&["read", "--address", "127.0.0.1:1", "--timeout", "1"]);
    assert!(!o.status.success());
}

#[test]
fn a_port_that_does_not_answer_or_is_not_there_is_an_error_after_the_time_limit() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let link = TcpLink::connect(&address, Duration::from_millis(300)).unwrap();
    let mut link = link;
    let started = std::time::Instant::now();
    assert!(link.exchange("$$").is_err());
    assert!(started.elapsed() < Duration::from_secs(5));
    drop(listener);
    assert!(TcpLink::connect("127.0.0.1:1", Duration::from_millis(300)).is_err());
    assert!(TcpLink::connect("not an address", Duration::from_millis(300)).is_err());
}

/// A serial controller as it really talks: a banner of a restart, messages of its own, an `ok` for every line that ends and a status for a `?` byte. It is made of bytes in memory.
#[derive(Default)]
struct Wire {
    said: std::collections::VecDeque<u8>,
    typed: Vec<u8>,
    got: Vec<u8>,
    mode: u8,
}

impl Wire {
    fn say(&mut self, text: &str) {
        self.said.extend(text.bytes());
    }
}

impl Read for Wire {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.said.is_empty() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        let n = out.len().min(self.said.len());
        for (to, byte) in out.iter_mut().zip(self.said.drain(..n)) {
            *to = byte;
        }
        Ok(n)
    }
}

impl Write for Wire {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        for &b in bytes {
            self.got.push(b);
            match b {
                b'?' => self.say("<Idle|MPos:0.000,0.000,0.000|FS:0,0>\r\n"),
                b'\n' => {
                    let line =
                        String::from_utf8_lossy(&std::mem::take(&mut self.typed)).to_string();
                    let answer = match line.as_str() {
                        "$$" => format!(
                            "[MSG:'$H'|'$X' to unlock]\r\n$30=1000\r\n$31=0\r\n<Idle|MPos:0,0,0>\r\n$32={}\r\nok\r\n",
                            self.mode
                        ),
                        "$32=1" => {
                            self.mode = 1;
                            "ok\r\n".to_string()
                        }
                        _ => "ok\r\n".to_string(),
                    };
                    self.say(&answer);
                }
                _ => self.typed.push(b),
            }
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn the_banner_and_the_messages_of_a_serial_controller_are_passed_over_and_the_state_is_one_byte() {
    let mut wire = Wire::default();
    wire.say("\r\nGrbl 1.1h ['$' for help]\r\n");
    let mut s = Session::new(StreamLink::over(wire, Duration::from_secs(5)));
    assert_eq!(s.state().unwrap(), "Idle");
    assert_eq!(s.read().unwrap().get(32), Some(0.0));
    s.laser_mode(true, BOTH).unwrap();
    assert_eq!(s.read().unwrap().get(32), Some(1.0));
}

#[test]
fn an_endless_line_a_silent_controller_and_endless_chatter_are_errors() {
    for said in ["x".repeat(4000), String::new(), "[MSG:a]\r\n".repeat(700)] {
        let mut wire = Wire::default();
        wire.say(&said);
        // the answer to `$$` comes after what was already waiting, so only the chatter before it is seen
        struct Mute(Wire);
        impl Read for Mute {
            fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
                self.0.read(out)
            }
        }
        impl Write for Mute {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut link = StreamLink::over(Mute(wire), Duration::from_secs(5));
        assert!(link.exchange("$$").is_err(), "{}", said.len());
    }
}

#[test]
fn the_serial_port_is_off_until_the_settings_say_otherwise() {
    use eh3d_phoenix_laser::vconfig;
    assert!(!vconfig::Settings::default().grbl.serial);
    let on =
        vconfig::parse("[grbl]\nserial = on\nserial_baud = 57600\nserial_settle_ms = 0\n").unwrap();
    assert!(on.grbl.serial && on.grbl.serial_baud == 57600 && on.grbl.serial_settle_ms == 0);
    assert!(vconfig::parse("[grbl]\nserial_baud = 1200\n").is_err());
    assert!(vconfig::parse("[grbl]\nserial_settle_ms = 60000\n").is_err());
    // a project never turns it on
    let kept = eh3d_phoenix_laser::suitewin::keep_my_limits(&vconfig::Settings::default(), on);
    assert!(!kept.grbl.serial);
}

#[test]
fn the_command_opens_no_serial_port_without_the_feature_the_setting_and_the_confirmation() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("grbl_serial_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let on = dir.join("on.cfg");
    std::fs::write(&on, "[grbl]\nserial = on\nserial_settle_ms = 0\n").unwrap();
    let on = on.to_str().unwrap();
    // a port that does not exist: nothing real is ever opened
    let port = "eh3d-test-no-such-port";
    let run = |args: &[&str]| {
        let o = grbl(args);
        assert!(!o.status.success(), "{args:?}");
        complained(&o)
    };
    let off = run(&["read", "--serial", port, "--confirm-open"]);
    let unconfirmed = run(&["read", "--serial", port, "--config", on]);
    let tried = run(&["read", "--serial", port, "--config", on, "--confirm-open"]);
    if cfg!(feature = "serial") {
        assert!(off.contains("serial = on"), "{off}");
        assert!(unconfirmed.contains("--confirm-open"), "{unconfirmed}");
        assert!(tried.contains("could not be opened"), "{tried}");
    } else {
        for said in [&off, &unconfirmed, &tried] {
            assert!(said.contains("feature serial"), "{said}");
        }
    }
    run(&["read", "--serial", port, "--simulator"]);
    run(&["read", "--simulator", "--confirm-open"]);
    run(&["ports", "--simulator"]);
}
