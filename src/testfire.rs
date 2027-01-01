// =============================================================================
// EH3D-PHOENIX-LASER - src/testfire.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The test fire that lasts only while a button is held. Nothing here ever turns the laser on and waits to turn it off: a press is a row of short pulses that end by themselves, and the
//! next one is sent only while the button is still held and the screen keeps saying so. Letting go, losing the keyboard, closing the window, a screen that hangs, a program that ends or a
//! link that is cut all come to the same thing: no further pulse is sent, and the pulse on the way ends on the machine. A press has a longest time of its own as well.
//!
//! On a machine whose jobs go to its real controller a pulse is a job of the kind `test_fire`, started only with the authorization of its hash.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::server::{Conn, Order};

/// How long the button counts as held after the screen last said so.
pub const DEADMAN: Duration = Duration::from_millis(300);
/// How long after the end of its time the job of a pulse may take to be known as over, before the machine is stopped.
const JOB_GRACE: Duration = Duration::from_secs(3);
/// Why a job is not started once the button is let go.
pub(crate) const NOT_STARTED: &str =
    "the button was let go before the job started: nothing was fired";
/// The wait between two looks at the button or at a job.
const STEP: Duration = Duration::from_millis(10);

/// The button of a test fire as the thread that fires sees it: held only while the screen goes on saying so. Once let go, or once the screen has been silent for [`DEADMAN`], it stays
/// let go: a new press is a new button.
#[derive(Debug)]
pub struct Deadman {
    released: AtomicBool,
    until: Mutex<Instant>,
}

impl Deadman {
    pub fn pressed() -> Arc<Deadman> {
        Arc::new(Deadman {
            released: AtomicBool::new(false),
            until: Mutex::new(Instant::now() + DEADMAN),
        })
    }

    /// The button is still held.
    pub fn keep(&self) {
        if !self.held() {
            return;
        }
        if let Ok(mut until) = self.until.lock() {
            *until = Instant::now() + DEADMAN;
        }
    }

    pub fn release(&self) {
        self.released.store(true, Ordering::SeqCst);
    }

    pub fn held(&self) -> bool {
        if self.released.load(Ordering::SeqCst) {
            return false;
        }
        let fresh = self.until.lock().is_ok_and(|until| Instant::now() < *until);
        if !fresh {
            self.release();
        }
        fresh
    }
}

/// What one press may do: the power (percent of full power), the length of each pulse and the longest the press lasts (s).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    pub power_pct: f64,
    pub pulse_s: f64,
    pub max_hold_s: f64,
}

/// Why a press is over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// The button was let go, or the screen stopped saying that it was held.
    LetGo,
    /// The longest time of one press is up.
    TimeUp,
    /// The machine takes the pulse only as a job that a person authorises: its hash. Nothing was started.
    Authorize(String),
    /// The server answered that it did not fire.
    NotFired,
    /// The server refused, or was not reached.
    Failed(String),
    /// The job of a pulse is not known to be over: `stopped` says whether the server took the stop that was sent for it.
    Unconfirmed { job: String, stopped: bool },
}

#[derive(Debug, Clone, Default)]
pub struct Progress {
    /// The pulses the server took.
    pub pulses: u32,
    pub end: Option<End>,
}

/// One press: a thread of its own sends the pulses. Dropping it lets the button go.
#[derive(Debug)]
pub struct Burst {
    button: Arc<Deadman>,
    progress: Arc<Mutex<Progress>>,
}

impl Burst {
    /// Starts to fire over `conn`, with the authorization of the hash the person was shown, when there is one.
    pub fn start(mut conn: Conn, plan: Plan, approved: Option<&str>) -> Burst {
        let button = Deadman::pressed();
        let progress = Arc::new(Mutex::new(Progress::default()));
        if let Some(hash) = approved {
            conn.approve(hash);
        }
        conn.start_only_while(button.clone());
        let (b, p) = (button.clone(), progress.clone());
        thread::spawn(move || {
            let end = run(&mut conn, plan, &b, &p);
            if let Ok(mut held) = p.lock() {
                held.end = Some(end);
            }
        });
        Burst { button, progress }
    }

    /// The button is still held.
    pub fn keep(&self) {
        self.button.keep();
    }

    /// The button is let go.
    pub fn release(&self) {
        self.button.release();
    }

    pub fn progress(&self) -> Progress {
        self.progress.lock().map(|p| p.clone()).unwrap_or_default()
    }

    /// Nothing more is sent: the thread is done.
    pub fn over(&self) -> bool {
        self.progress().end.is_some()
    }
}

impl Drop for Burst {
    fn drop(&mut self) {
        self.button.release();
    }
}

fn run(conn: &mut Conn, plan: Plan, button: &Deadman, progress: &Mutex<Progress>) -> End {
    let seconds = plan.pulse_s.min(plan.max_hold_s);
    let begun = Instant::now();
    let mut as_job = false;
    let mut pulses = 0u32;
    loop {
        if !button.held() {
            return End::LetGo;
        }
        // a pulse that would go past the longest press is not sent
        if pulses > 0 && begun.elapsed().as_secs_f64() + seconds > plan.max_hold_s {
            return End::TimeUp;
        }
        let sent = Instant::now();
        if let Err(end) = pulse(conn, plan.power_pct, seconds, &mut as_job, button) {
            return end;
        }
        pulses += 1;
        if let Ok(mut p) = progress.lock() {
            p.pulses = pulses;
        }
        while sent.elapsed().as_secs_f64() < seconds && button.held() {
            thread::sleep(STEP);
        }
    }
}

fn pulse(
    conn: &mut Conn,
    power: f64,
    seconds: f64,
    as_job: &mut bool,
    button: &Deadman,
) -> Result<(), End> {
    if !*as_job {
        match conn.test_fire(power, seconds) {
            Ok(info) if info.fired => return Ok(()),
            Ok(_) => return Err(End::NotFired),
            Err(why) if why.wants_test_fire_job() => *as_job = true,
            Err(why) => return Err(End::Failed(why.text)),
        }
        if !button.held() {
            return Err(End::LetGo);
        }
    }
    let job = match conn.test_fire_job(power, seconds) {
        Ok(job) => job,
        Err(why) => {
            return Err(match conn.asked_authorization() {
                Some(hash) => End::Authorize(hash.to_string()),
                None if why.text == NOT_STARTED => End::LetGo,
                None => End::Failed(why.text),
            })
        }
    };
    let deadline = Instant::now() + Duration::from_secs_f64(seconds) + JOB_GRACE;
    let mut state = job.state.clone();
    let mut over = job.finished();
    while !over && Instant::now() < deadline {
        thread::sleep(STEP);
        if let Ok(now) = conn.job(&job.id) {
            over = now.finished();
            state = now.state;
        }
    }
    if !over {
        let stopped = conn.order(&job.id, Order::Stop).is_ok();
        return Err(End::Unconfirmed {
            job: job.id,
            stopped,
        });
    }
    if state == "done" {
        Ok(())
    } else {
        Err(End::Failed(format!("the job {} ended as {state}", job.id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::sim::LaserSim;
    use eh3d_serverclient as sc;

    fn conn(sim: &LaserSim) -> Conn {
        let mut link = sc::Settings::default();
        link.set("server_address", "10.0.0.2:18200").unwrap();
        link.set("server_token", "op").unwrap();
        link.set("server_machine", "laser-1").unwrap();
        link.set("server_retries", "0").unwrap();
        Conn::over(
            sc::Client::new(link, Box::new(sim.clone())),
            "laser-1",
            sc::Lang::En,
        )
    }

    #[test]
    fn a_button_that_was_let_go_or_not_renewed_never_counts_as_held_again() {
        let button = Deadman::pressed();
        assert!(button.held());
        button.release();
        button.keep();
        assert!(!button.held());
        let silent = Deadman::pressed();
        thread::sleep(DEADMAN + Duration::from_millis(100));
        silent.keep();
        assert!(!silent.held());
    }

    #[test]
    fn the_job_of_a_test_fire_is_not_started_once_the_button_is_let_go() {
        let sim = LaserSim::new("op", "adm");
        sim.ask_authorizations();
        let mut c = conn(&sim);
        c.approve(crate::server::sim::JOB_HASH);
        let button = Deadman::pressed();
        button.release();
        c.start_only_while(button);
        assert!(c.test_fire_job(1.0, 0.1).is_err());
        assert!(!sim.seen().iter().any(|r| r.ends_with("/start")));
        assert!(sim.fires().is_empty());
    }
}
