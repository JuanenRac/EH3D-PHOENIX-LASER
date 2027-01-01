// =============================================================================
// EH3D-PHOENIX-LASER - tests/server_cli.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The `server` command works against a server that is a real socket: a stand-in for the laser plugin of the server (the one of the library, in memory) answers plain HTTP on the loopback of this
//! computer, and the program is run as a child process with a settings file. Nothing here reaches a real server or a real laser.

use eh3d_phoenix_laser::server::sim::{LaserSim, JOB_HASH};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");
const OPERATOR: &str = "operator-token-0001";
const ADMIN: &str = "admin-token-0002";
const PROGRAM: &str = "G21\nG90\nM4 S0\nG0 X0 Y0\nG1 X10 Y0 S300 F600\nS0\nM5\nM2\n";

/// A server on the loopback that answers with the stand-in, until it is dropped.
struct Server {
    port: u16,
    sim: LaserSim,
    stop: Arc<AtomicBool>,
    /// Set: a reading of a job gets no answer any more, the connection is closed.
    deaf: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

fn answer(stream: &mut TcpStream, sim: &LaserSim, deaf: bool) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut raw = Vec::new();
    let mut chunk = [0u8; 4096];
    let (head_end, length) = loop {
        let n = match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => n,
        };
        raw.extend_from_slice(&chunk[..n]);
        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&raw[..pos]).to_string();
            let length = head
                .lines()
                .filter_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                })
                .next()
                .unwrap_or(0);
            break (pos + 4, length);
        }
    };
    while raw.len() < head_end + length {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => raw.extend_from_slice(&chunk[..n]),
        }
    }
    let head = String::from_utf8_lossy(&raw[..head_end]).to_string();
    let body = String::from_utf8_lossy(&raw[head_end..head_end + length]).to_string();
    let mut lines = head.lines();
    let mut parts = lines.next().unwrap_or("").split_whitespace();
    let (method, path) = (
        parts.next().unwrap_or("").to_string(),
        parts.next().unwrap_or("").to_string(),
    );
    let token = lines
        .filter_map(|l| l.strip_prefix("Authorization: Bearer "))
        .next()
        .map(str::to_string);
    if deaf && method == "GET" && path.starts_with("/api/v1/work/jobs/") {
        return;
    }
    let (status, reply) = sim.handle(
        &method,
        &path,
        token.as_deref(),
        (!body.is_empty()).then_some(body.as_str()),
    );
    let text = format!(
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
        reply.len()
    );
    let _ = stream.write_all(text.as_bytes());
}

impl Server {
    fn start() -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port on the loopback");
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let sim = LaserSim::new(OPERATOR, ADMIN);
        let stop = Arc::new(AtomicBool::new(false));
        let deaf = Arc::new(AtomicBool::new(false));
        let (s, flag, silent) = (sim.clone(), stop.clone(), deaf.clone());
        let thread = thread::spawn(move || {
            while !flag.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        answer(&mut stream, &s, silent.load(Ordering::SeqCst));
                    }
                    Err(_) => thread::sleep(Duration::from_millis(5)),
                }
            }
        });
        Server {
            port,
            sim,
            stop,
            deaf,
            thread: Some(thread),
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A folder of the test with the program and a settings file for the server on `port`.
struct Work(PathBuf);

impl Work {
    fn new(port: u16, token: &str, extra: &str) -> Work {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("eh3d-laser-server-cli-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("job.nc"), PROGRAM).unwrap();
        let mut cfg = format!(
            "[server]\nserver_address = 127.0.0.1:{port}\nserver_machine = laser-1\nserver_retries = 0\nserver_timeout_s = 5\n"
        );
        if !token.is_empty() {
            cfg.push_str(&format!("server_token = {token}\n"));
        }
        cfg.push_str(extra);
        fs::write(dir.join("laser.cfg"), cfg).unwrap();
        Work(dir)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn run(&self, args: &[&str]) -> Output {
        self.run_with(args, None)
    }

    fn run_with(&self, args: &[&str], token_env: Option<&str>) -> Output {
        let mut c = Command::new(BIN);
        // the program never reaches the keychain of the computer that runs the tests
        c.env("EH3D_KEYCHAIN", "off");
        c.arg("server");
        c.args(args);
        c.args(["--config", self.path("laser.cfg").to_str().unwrap()]);
        c.env_remove("PHOENIX_LASER_SERVER_TOKEN");
        if let Some(t) = token_env {
            c.env("PHOENIX_LASER_SERVER_TOKEN", t);
        }
        c.output().expect("the program runs")
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).to_string()
}

fn never_shows_the_token(o: &Output) {
    for t in [OPERATOR, ADMIN] {
        assert!(
            !out(o).contains(t) && !err(o).contains(t),
            "the token was printed"
        );
    }
}

#[test]
fn the_status_says_whether_the_server_is_there_and_whether_the_machine_is_latched() {
    let server = Server::start();
    let w = Work::new(server.port, OPERATOR, "");
    let o = w.run(&["status"]);
    assert!(o.status.success(), "{}", err(&o));
    let text = out(&o);
    assert!(text.contains("eh3d-server"), "{text}");
    assert!(
        text.contains("machine laser-1: idle, not latched"),
        "{text}"
    );
    never_shows_the_token(&o);
    // without a token the server is asked about its health only
    let w2 = Work::new(server.port, "", "");
    let o = w2.run(&["status"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(out(&o).contains("no token"), "{}", out(&o));
    // a latched machine is said to be latched
    server.sim.latch();
    let o = w.run(&["status"]);
    assert!(
        out(&o).contains("latched by the emergency stop"),
        "{}",
        out(&o)
    );
}

#[test]
fn the_status_says_where_the_jobs_of_the_machine_go() {
    let server = Server::start();
    let w = Work::new(server.port, OPERATOR, "");
    for (real, said) in [
        (
            None,
            "jobs: the server does not say whether they are simulated",
        ),
        (
            Some(false),
            "jobs: are simulated, nothing goes to a controller",
        ),
        (Some(true), "jobs: go to the real controller of the machine"),
    ] {
        if let Some(real) = real {
            server.sim.jobs_go_to_controller(real);
        }
        let o = w.run(&["status"]);
        assert!(o.status.success(), "{}", err(&o));
        assert!(out(&o).contains(said), "{}", out(&o));
    }
}

#[test]
fn a_program_is_sent_followed_to_its_end_and_the_server_sees_it_in_a_job() {
    let server = Server::start();
    let w = Work::new(server.port, OPERATOR, "");
    let job = w.path("job.nc");
    let o = w.run(&["send", job.to_str().unwrap(), "--follow", "--name", "plate"]);
    assert!(o.status.success(), "{} {}", out(&o), err(&o));
    let text = out(&o);
    assert!(
        text.contains("job w-1 on laser-1: running, 0 of 8 lines"),
        "{text}"
    );
    assert!(
        text.contains("100 %") && text.contains("job w-1: done"),
        "{text}"
    );
    never_shows_the_token(&o);
    let seen = server.sim.seen();
    assert!(
        seen.contains(&"POST /api/v1/work/jobs".to_string()),
        "{seen:?}"
    );
    assert!(
        seen.contains(&"POST /api/v1/work/jobs/w-1/start".to_string()),
        "{seen:?}"
    );
    let bodies = server.sim.bodies();
    let made = &bodies[seen
        .iter()
        .position(|s| s == "POST /api/v1/work/jobs")
        .unwrap()];
    assert!(
        made.contains("\"name\":\"plate\"") && made.contains("\"app\":\"laser\""),
        "{made}"
    );
    assert!(made.contains("G1 X10 Y0 S300 F600"), "{made}");
    // the job can be asked after
    let o = w.run(&["job", "w-1"]);
    assert!(
        o.status.success() && out(&o).contains("job w-1: done"),
        "{} {}",
        out(&o),
        err(&o)
    );
}

#[test]
fn a_program_that_fails_the_local_check_is_not_sent() {
    let server = Server::start();
    // 30 % of full power against a limit of 10 %
    let w = Work::new(
        server.port,
        OPERATOR,
        "\n[defaults]\nmode = skip\n\n[machine]\nmax_power_percent = 10\n",
    );
    let job = w.path("job.nc");
    let o = w.run(&["send", job.to_str().unwrap()]);
    assert!(!o.status.success());
    assert!(err(&o).contains("not sent"), "{}", err(&o));
    assert!(
        !server.sim.seen().iter().any(|s| s.starts_with("POST")),
        "{:?}",
        server.sim.seen()
    );
    // a program outside of the bed
    let w = Work::new(
        server.port,
        OPERATOR,
        "\n[machine]\nbed_x_mm = 5\nbed_y_mm = 5\n",
    );
    let o = w.run(&["send", w.path("job.nc").to_str().unwrap()]);
    assert!(
        !o.status.success() && err(&o).contains("not sent"),
        "{}",
        err(&o)
    );
    // a file that is not UTF-8 text, a file that is not there
    fs::write(w.path("bin.nc"), b"G1 X1 ;\xe9\n").unwrap();
    let o = w.run(&["send", w.path("bin.nc").to_str().unwrap()]);
    assert!(err(&o).contains("not UTF-8"), "{}", err(&o));
    let o = w.run(&["send", w.path("none.nc").to_str().unwrap()]);
    assert!(!o.status.success());
    assert!(server.sim.seen().is_empty(), "{:?}", server.sim.seen());
}

#[test]
fn the_stop_is_an_emergency_stop_that_latches_and_only_the_administrator_releases() {
    let server = Server::start();
    let w = Work::new(server.port, OPERATOR, "");
    let job = w.path("job.nc");
    // a job that is still running when the stop comes: send without following, then stop it
    let o = w.run(&["send", job.to_str().unwrap()]);
    assert!(o.status.success(), "{}", err(&o));
    let o = w.run(&["pause", "w-1"]);
    assert!(
        out(&o).contains("job w-1: paused"),
        "{} {}",
        out(&o),
        err(&o)
    );
    let o = w.run(&["resume", "w-1"]);
    assert!(
        out(&o).contains("job w-1: running"),
        "{} {}",
        out(&o),
        err(&o)
    );
    let o = w.run(&["stop", "w-1"]);
    assert!(o.status.success(), "{}", err(&o));
    let text = out(&o);
    assert!(text.contains("job w-1: cancelled"), "{text}");
    assert!(
        text.contains("the machine is latched by the emergency stop"),
        "{text}"
    );
    assert!(server.sim.latched());
    // a latched machine is not sent a program
    let o = w.run(&["send", job.to_str().unwrap()]);
    assert!(!o.status.success());
    assert!(err(&o).contains("emergency stop"), "{}", err(&o));
    // the operator is not allowed to release it
    let o = w.run(&["release"]);
    assert!(!o.status.success());
    assert!(server.sim.latched());
    // the administrator, with the token in the environment, is
    // (the settings file holds the operator token, and it wins over the environment: the administrator's token has to be the only one)
    let o = w.run_with(&["release"], Some(ADMIN));
    assert!(!o.status.success());
    assert!(
        server.sim.latched(),
        "the token of the file is the one that is used"
    );
    let w2 = Work::new(server.port, "", "");
    let o = w2.run_with(&["release"], Some(ADMIN));
    assert!(o.status.success(), "{}", err(&o));
    assert!(out(&o).contains("released"), "{}", out(&o));
    never_shows_the_token(&o);
    assert!(!server.sim.latched());
    let o = w2.run_with(&["release"], Some(ADMIN));
    assert!(out(&o).contains("was not latched"), "{}", out(&o));
    // and a program goes again
    let o = w.run(&["send", job.to_str().unwrap()]);
    assert!(o.status.success(), "{}", err(&o));
}

#[test]
fn what_is_missing_or_wrong_is_an_error_that_names_it() {
    let server = Server::start();
    let w = Work::new(server.port, OPERATOR, "");
    // no command, an unknown command, a missing job id, an extra word, an unknown option
    for (args, needle) in [
        (vec![], "server needs"),
        (vec!["hello"], "not a server command"),
        (vec!["job"], "needs the id of a job"),
        (vec!["send"], "needs a G-code program"),
        (vec!["status", "extra"], "unexpected argument"),
        (vec!["status", "--oops"], "unknown option"),
        (
            vec!["status", "--follow"],
            "--follow and --name are for send",
        ),
        (vec!["job", "a/b"], "cannot go into a request"),
    ] {
        let o = w.run(&args);
        assert!(!o.status.success(), "{args:?}");
        assert!(err(&o).contains(needle), "{args:?}: {}", err(&o));
    }
    // no address, no machine, no token
    let bare =
        std::env::temp_dir().join(format!("eh3d-laser-server-bare-{}.cfg", std::process::id()));
    fs::write(&bare, "[server]\nserver_machine = laser-1\n").unwrap();
    let o = Command::new(BIN)
        .env("EH3D_KEYCHAIN", "off")
        .args(["server", "status", "--config", bare.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(err(&o).contains("server_address is empty"), "{}", err(&o));
    let o = Command::new(BIN)
        .env("EH3D_KEYCHAIN", "off")
        .args([
            "server",
            "status",
            "--address",
            "127.0.0.1:1",
            "--config",
            bare.to_str().unwrap(),
            "--machine",
            "../x",
        ])
        .output()
        .unwrap();
    assert!(
        !o.status.success() && err(&o).contains("server_machine"),
        "{}",
        err(&o)
    );
    let o = Command::new(BIN)
        .env("EH3D_KEYCHAIN", "off")
        .args([
            "server",
            "stop",
            "w-1",
            "--address",
            "127.0.0.1:1",
            "--machine",
            "laser-1",
        ])
        .env_remove("PHOENIX_LASER_SERVER_TOKEN")
        .output()
        .unwrap();
    assert!(err(&o).contains("server_token is empty"), "{}", err(&o));
    let _ = fs::remove_file(&bare);
    // a server that is not there
    let w = Work::new(1, OPERATOR, "");
    let o = w.run(&["status"]);
    assert!(!o.status.success());
    assert!(!err(&o).is_empty());
    never_shows_the_token(&o);
    // a token the server does not know
    let w = Work::new(server.port, "not-the-token", "");
    let o = w.run(&["stop", "w-1"]);
    assert!(!o.status.success());
    assert!(!err(&o).contains("not-the-token"));
}

#[test]
fn the_settings_of_the_server_are_in_the_example_and_in_the_help() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let example = fs::read_to_string(root.join("examples/plate.cfg")).unwrap();
    for key in [
        "server_address",
        "server_token",
        "server_machine",
        "server_timeout_s",
        "server_retries",
        "server_mdns",
    ] {
        assert!(example.contains(key), "{key}");
    }
    let help = Command::new(BIN)
        .env("EH3D_KEYCHAIN", "off")
        .arg("help")
        .output()
        .unwrap();
    let text = out(&help);
    assert!(
        text.contains("phoenix-laser server status|release"),
        "{text}"
    );
    assert!(text.contains("EMERGENCY STOP"), "{text}");
    assert!(text.contains("PHOENIX_LASER_SERVER_TOKEN"), "{text}");
}

const PLATE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40mm" height="30mm" viewBox="0 0 40 30">
  <rect x="2" y="2" width="30" height="20" fill="none" stroke="#ff0000"/>
  <path d="M5,25 L20,25" fill="none" stroke="#0000ff"/>
</svg>"##;

#[test]
fn a_drawing_at_the_default_power_is_held_back_by_the_limit_of_what_is_sent_and_a_higher_limit_lets_it_go(
) {
    let server = Server::start();
    // a layer that is cut with no power said has the default power of the program, which is over 40 %
    let w = Work::new(
        server.port,
        OPERATOR,
        "[layer #0000ff]\nmode = engrave\npower = 12\n",
    );
    let drawing = w.path("plate.svg");
    fs::write(&drawing, PLATE_SVG).unwrap();
    let o = w.run(&["vector", drawing.to_str().unwrap(), "--name", "plate"]);
    assert!(!o.status.success(), "{} {}", out(&o), err(&o));
    assert!(
        err(&o).contains("max_power_percent of [send]"),
        "{}",
        err(&o)
    );
    assert!(
        !server
            .sim
            .bodies()
            .iter()
            .any(|b| b.contains("\"kind\":\"vector\"")),
        "nothing reached the server"
    );
    never_shows_the_token(&o);
    // raised in the file, it goes
    let raised = Work::new(
        server.port,
        OPERATOR,
        "[send]\nmax_power_percent = 80\n[layer #0000ff]\nmode = engrave\npower = 12\n",
    );
    let drawing = raised.path("plate.svg");
    fs::write(&drawing, PLATE_SVG).unwrap();
    let o = raised.run(&["vector", drawing.to_str().unwrap(), "--name", "plate"]);
    assert!(o.status.success(), "{} {}", out(&o), err(&o));
}

#[test]
fn a_drawing_is_sent_as_a_vector_job_with_its_layers_and_followed_to_its_end() {
    let server = Server::start();
    let w = Work::new(
        server.port,
        OPERATOR,
        "[defaults]\npower = 30\n[layer #0000ff]\nmode = engrave\npower = 12\n",
    );
    let drawing = w.path("plate.svg");
    fs::write(&drawing, PLATE_SVG).unwrap();
    let o = w.run(&[
        "vector",
        drawing.to_str().unwrap(),
        "--follow",
        "--name",
        "plate",
    ]);
    assert!(o.status.success(), "{} {}", out(&o), err(&o));
    let text = out(&o);
    assert!(text.contains("job w-1 on laser-1: running"), "{text}");
    assert!(text.contains("2 layers, 2 paths"), "{text}");
    assert!(text.contains("job w-1: done"), "{text}");
    never_shows_the_token(&o);
    let bodies = server.sim.bodies();
    let made = bodies
        .iter()
        .find(|b| b.contains("\"kind\":\"vector\""))
        .expect("the vector job reached the server");
    assert!(made.contains("\"layer\":\"#ff0000\"") && made.contains("\"layer\":\"#0000ff\""));
    assert!(made.contains("\"mode\":\"engrave\"") && made.contains("\"power_pct\":12"));
    // a note says what the server does not apply, on stderr
    assert!(err(&o).contains("hatch"), "{}", err(&o));
}

#[test]
fn a_drawing_over_a_limit_of_the_machine_or_a_machine_that_is_latched_is_not_sent() {
    let server = Server::start();
    let w = Work::new(
        server.port,
        OPERATOR,
        "[machine]\nmax_power_percent = 20\n[defaults]\npower = 10\n",
    );
    let drawing = w.path("plate.svg");
    fs::write(&drawing, PLATE_SVG).unwrap();
    // a layer that asks for more than the machine of the settings allows is refused before anything is read or sent
    let o = w.run(&["vector", drawing.to_str().unwrap(), "--power", "50"]);
    assert!(!o.status.success());
    assert!(err(&o).contains("limit of power"), "{}", err(&o));
    assert!(server.sim.seen().is_empty(), "{:?}", server.sim.seen());
    // within the limit it goes, and a latched machine is not sent anything
    let o = w.run(&["vector", drawing.to_str().unwrap()]);
    assert!(o.status.success(), "{} {}", out(&o), err(&o));
    server.sim.latch();
    let o = w.run(&["vector", drawing.to_str().unwrap()]);
    assert!(!o.status.success());
    assert!(err(&o).contains("emergency stop"), "{}", err(&o));
    // a file that is not a drawing and a missing drawing are told
    let junk = w.path("junk.txt");
    fs::write(&junk, "x").unwrap();
    let o = w.run(&["vector", junk.to_str().unwrap()]);
    assert!(
        !o.status.success() && err(&o).contains("it is not an SVG"),
        "{}",
        err(&o)
    );
    let o = w.run(&["vector"]);
    assert!(
        !o.status.success() && err(&o).contains("a drawing (SVG or DXF)"),
        "{}",
        err(&o)
    );
}

#[test]
fn a_test_fire_the_server_did_not_do_is_not_a_success() {
    let server = Server::start();
    server.sim.misfire();
    let w = Work::new(server.port, OPERATOR, "");
    let o = w.run(&["test-fire", "--power-percent", "1", "--confirm-fire"]);
    assert!(!o.status.success(), "{}", out(&o));
    assert!(err(&o).contains("did not fire"), "{}", err(&o));
}

#[test]
fn a_test_fire_needs_the_confirmation_and_the_limits_and_the_server_refuses_what_is_over_its_own() {
    let server = Server::start();
    let w = Work::new(server.port, OPERATOR, "");
    // it lights the laser: not without the confirmation, and then the server sees nothing
    let o = w.run(&["test-fire", "--power-percent", "1"]);
    assert!(!o.status.success());
    assert!(err(&o).contains("--confirm-fire"), "{}", err(&o));
    assert!(server.sim.seen().is_empty());
    let o = w.run(&["test-fire", "--confirm-fire"]);
    assert!(
        !o.status.success() && err(&o).contains("--power-percent"),
        "{}",
        err(&o)
    );
    // the limits of the command line are checked before anything leaves
    for args in [
        &["test-fire", "--power-percent", "0", "--confirm-fire"][..],
        &["test-fire", "--power-percent", "101", "--confirm-fire"][..],
        &[
            "test-fire",
            "--power-percent",
            "1",
            "--seconds",
            "11",
            "--confirm-fire",
        ][..],
        &["test-fire", "--power-percent", "x", "--confirm-fire"][..],
    ] {
        let o = w.run(args);
        assert!(!o.status.success(), "{args:?}");
    }
    assert!(server.sim.fires().is_empty());
    let o = w.run(&[
        "test-fire",
        "--power-percent",
        "1",
        "--seconds",
        "0.2",
        "--confirm-fire",
    ]);
    assert!(o.status.success(), "{} {}", out(&o), err(&o));
    assert!(
        out(&o).contains("fired 1 % for 0.2 s on laser-1"),
        "{}",
        out(&o)
    );
    never_shows_the_token(&o);
    assert_eq!(server.sim.fires(), vec![(1.0, 0.2)]);
    // over the limit of a test fire of the machine of the server: it says so and nothing is fired
    let o = w.run(&["test-fire", "--power-percent", "5", "--confirm-fire"]);
    assert!(!o.status.success());
    assert!(err(&o).contains("test fire"), "{}", err(&o));
    assert_eq!(server.sim.fires().len(), 1);
    // an emergency stop that holds the machine
    server.sim.latch();
    let o = w.run(&["test-fire", "--power-percent", "1", "--confirm-fire"]);
    assert!(!o.status.success());
    assert!(
        err(&o).to_lowercase().contains("emergency stop"),
        "{}",
        err(&o)
    );
    assert_eq!(server.sim.fires().len(), 1);
    // the options of a test fire are not for the other commands
    let o = w.run(&["status", "--confirm-fire"]);
    assert!(
        !o.status.success() && err(&o).contains("test-fire"),
        "{}",
        err(&o)
    );
}

#[test]
fn the_help_tells_the_vector_and_test_fire_commands() {
    let help = Command::new(BIN)
        .env("EH3D_KEYCHAIN", "off")
        .arg("help")
        .output()
        .unwrap();
    let text = out(&help);
    assert!(
        text.contains("phoenix-laser server vector DRAWING.svg|dxf"),
        "{text}"
    );
    assert!(
        text.contains("phoenix-laser server test-fire --power-percent P"),
        "{text}"
    );
    assert!(text.contains("--confirm-fire"), "{text}");
    assert!(
        text.contains("phoenix-laser server adjust [--power-percent P] [--speed-percent S]"),
        "{text}"
    );
    assert!(text.contains("--confirm-raise"), "{text}");
}

#[test]
fn a_job_that_runs_is_adjusted_from_the_command_line_and_what_burns_more_is_asked_for_twice() {
    let server = Server::start();
    let w = Work::new(server.port, OPERATOR, "");
    let job = w.path("job.nc");
    assert!(w.run(&["send", job.to_str().unwrap()]).status.success());
    // the server has the adjustment off: nothing is adjusted and the reason is told
    let o = w.run(&["adjust", "--power-percent", "80"]);
    assert!(!o.status.success());
    assert!(err(&o).contains("laser_live_adjust"), "{}", err(&o));
    assert_eq!(server.sim.adjusted(), (100.0, 100.0));
    server.sim.allow_adjust(100.0, 100.0);
    let o = w.run(&["adjust", "--power-percent", "80"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(out(&o).contains("power 80 %"), "{}", out(&o));
    assert_eq!(server.sim.adjusted(), (80.0, 100.0));
    never_shows_the_token(&o);
    // a slower head burns more: it is asked for twice
    server.sim.allow_adjust(100.0, 50.0);
    let o = w.run(&["adjust", "--speed-percent", "80"]);
    assert!(!o.status.success());
    assert!(err(&o).contains("--confirm-raise"), "{}", err(&o));
    assert_eq!(server.sim.adjusted(), (80.0, 100.0));
    let o = w.run(&["adjust", "--speed-percent", "80", "--confirm-raise"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(server.sim.adjusted(), (80.0, 80.0));
    // what is not a whole percent, is out of the range or asks for nothing is not sent
    let before = server.sim.seen().len();
    for args in [
        vec!["adjust"],
        vec!["adjust", "--power-percent", "80.5"],
        vec!["adjust", "--power-percent", "5"],
        vec!["adjust", "--speed-percent", "250", "--confirm-raise"],
        vec!["adjust", "--power-percent", "120", "--confirm-raise"],
        vec!["adjust", "--power-percent", "abc"],
        vec!["status", "--speed-percent", "80"],
        vec!["send", "--confirm-raise"],
    ] {
        let o = w.run(&args);
        assert!(!o.status.success(), "{args:?}");
    }
    assert_eq!(
        server.sim.seen().len(),
        before,
        "nothing of it reached the server"
    );
    assert_eq!(server.sim.adjusted(), (80.0, 80.0));
}

#[test]
fn a_stop_whose_answer_does_not_say_that_the_job_ended_is_an_error() {
    // a server that takes the order and answers with nothing about the job
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port on the loopback");
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut chunk = [0u8; 4096];
            let _ = stream.read(&mut chunk);
            let _ = stream.write_all(
                b"HTTP/1.1 200 X\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
            );
        }
    });
    let w = Work::new(port, OPERATOR, "");
    let o = w.run(&["stop", "w-1"]);
    assert!(!o.status.success(), "{} {}", out(&o), err(&o));
    assert!(err(&o).contains("NOT confirmed"), "{}", err(&o));
}

#[test]
fn the_notes_of_the_reading_of_a_drawing_are_shown_before_it_is_sent_as_a_vector_job() {
    let server = Server::start();
    let w = Work::new(server.port, OPERATOR, "[defaults]\npower = 10\n");
    let drawing = w.path("plate.dxf");
    fs::write(
        &drawing,
        "0\nSECTION\n2\nENTITIES\n0\nLINE\n10\n0\n20\n0\n11\n10\n21\n0\n0\nDIMENSION\n10\n0\n20\n0\n0\nENDSEC\n0\nEOF\n",
    )
    .unwrap();
    let o = w.run(&["vector", drawing.to_str().unwrap()]);
    assert!(o.status.success(), "{} {}", out(&o), err(&o));
    assert!(err(&o).contains("DIMENSION"), "{}", err(&o));
}

#[test]
fn the_token_of_the_settings_is_not_sent_to_the_server_of_the_address_option() {
    let (own, other) = (Server::start(), Server::start());
    let w = Work::new(own.port, OPERATOR, "");
    let address = format!("127.0.0.1:{}", other.port);
    let o = w.run(&["stop", "w-1", "--address", &address]);
    assert!(!o.status.success());
    assert!(err(&o).contains("belongs to"), "{}", err(&o));
    assert!(other.sim.seen().is_empty(), "{:?}", other.sim.seen());
    never_shows_the_token(&o);
}

/// A vector job settles the token as the other commands do: one that stays in the file leaves the file readable by its owner only.
#[cfg(unix)]
#[test]
fn a_vector_job_settles_the_token_of_the_settings_file_as_the_other_commands_do() {
    use std::os::unix::fs::PermissionsExt;
    let server = Server::start();
    let w = Work::new(server.port, OPERATOR, "[defaults]\npower = 10\n");
    let drawing = w.path("plate.svg");
    fs::write(&drawing, PLATE_SVG).unwrap();
    let cfg = w.path("laser.cfg");
    fs::set_permissions(&cfg, fs::Permissions::from_mode(0o644)).unwrap();
    let o = w.run(&["vector", drawing.to_str().unwrap()]);
    assert!(o.status.success(), "{} {}", out(&o), err(&o));
    let mode = fs::metadata(&cfg).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn a_vector_job_is_noted_in_the_journal() {
    let server = Server::start();
    let w = Work::new(server.port, OPERATOR, "[defaults]\npower = 10\n");
    let log = w.path("jobs.journal");
    let mut config = fs::read_to_string(w.path("laser.cfg")).unwrap();
    config.push_str(&format!("[journal]\nauto = on\nfile = {}\n", log.display()));
    fs::write(w.path("laser.cfg"), config).unwrap();
    let drawing = w.path("part.svg");
    fs::write(
        &drawing,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20mm\" height=\"20mm\" viewBox=\"0 0 20 20\"><path d=\"M2 2 L18 2\" stroke=\"#f00\"/></svg>",
    )
    .unwrap();
    let o = w.run(&["vector", drawing.to_str().unwrap()]);
    assert!(o.status.success(), "{} {}", out(&o), err(&o));
    let noted = fs::read_to_string(&log).unwrap_or_default();
    assert!(noted.contains("vector job w-1"), "{noted}");
}

#[test]
fn a_server_that_stops_answering_while_a_job_is_followed_is_told_with_the_order_that_stops_it() {
    let server = Server::start();
    server.deaf.store(true, Ordering::SeqCst);
    let w = Work::new(server.port, OPERATOR, "");
    let job = w.path("job.nc");
    let o = w.run(&["send", job.to_str().unwrap(), "--follow"]);
    assert_eq!(o.status.code(), Some(1), "{}", err(&o));
    assert!(
        err(&o).contains("may still be running")
            && err(&o).contains("phoenix-laser server stop w-1"),
        "{}",
        err(&o)
    );
    never_shows_the_token(&o);
}

#[test]
fn a_job_for_a_real_controller_runs_only_with_the_authorization_that_was_asked() {
    let server = Server::start();
    server.sim.ask_authorizations();
    let w = Work::new(server.port, OPERATOR, "");
    let job = w.path("job.nc");
    let job = job.to_str().unwrap();
    // without it the job does not start, and the order that gives it is said
    let o = w.run(&["send", job, "--follow"]);
    assert_eq!(o.status.code(), Some(1), "{}", out(&o));
    assert!(
        err(&o).contains(&format!("--authorize {JOB_HASH}")),
        "{}",
        err(&o)
    );
    assert!(!out(&o).contains("done"), "{}", out(&o));
    // the authorization of another job starts nothing
    let other = "f".repeat(64);
    let o = w.run(&["send", job, "--follow", "--authorize", &other]);
    assert_eq!(o.status.code(), Some(1), "{}", out(&o));
    assert!(!out(&o).contains("done"), "{}", out(&o));
    // with the one that was asked it starts and is followed to its end
    let o = w.run(&["send", job, "--follow", "--authorize", JOB_HASH]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(out(&o).contains("done"), "{}", out(&o));
    never_shows_the_token(&o);
}
