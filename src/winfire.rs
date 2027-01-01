// =============================================================================
// EH3D-PHOENIX-LASER - src/winfire.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The test fire of the window: asked for, confirmed, and then fired only while the button is held (see [`crate::testfire`]). The button is there only when `[test_fire] button` of the
//! settings is on, which no project can do. Each confirmation is good for one press.

use std::time::{Duration, Instant};

use crate::lang::{fill, Msg};
use crate::server;
use crate::testfire::{Burst, End, Plan};
use crate::window::{Status, Window};

/// How long a confirmation waits for its press.
const ARMED_FOR: Duration = Duration::from_secs(30);

/// Makes the connection of a press in place of the one of the settings.
type Connect = Box<dyn Fn() -> server::Conn + Send>;

#[derive(Default)]
pub struct FirePane {
    asking: bool,
    armed: Option<Instant>,
    /// The hash of the job the person authorised for the next press.
    approved: Option<String>,
    burst: Option<Burst>,
    connect: Option<Connect>,
}

impl std::fmt::Debug for FirePane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FirePane")
            .field("asking", &self.asking)
            .field("armed", &self.armed)
            .field("burst", &self.burst)
            .finish_non_exhaustive()
    }
}

/// What the screen shows of the test fire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FireState {
    Idle,
    /// The question before the button is armed.
    Asking,
    /// Confirmed: the next press fires.
    Armed,
    Firing,
    /// The machine wants the authorization of the job with this hash.
    Authorize(String),
}

impl Window {
    /// The button is offered: the settings of the person turn it on and say where the machine is.
    pub fn fire_offered(&self) -> bool {
        self.settings.test_fire.button && self.server_configured()
    }

    /// Nothing is test fired while a job is followed or a stop is on its way.
    pub fn fire_blocked(&self) -> bool {
        self.server_active() || self.server_stop_pending()
    }

    fn fire_running(&self) -> bool {
        self.fire.burst.as_ref().is_some_and(|b| !b.over())
    }

    fn fire_armed(&self) -> bool {
        self.fire.armed.is_some_and(|at| at.elapsed() < ARMED_FOR)
    }

    pub fn fire_state(&self) -> FireState {
        if self.fire_running() {
            FireState::Firing
        } else if self.fire.asking {
            FireState::Asking
        } else if self.fire_armed() {
            FireState::Armed
        } else {
            match self.fire.burst.as_ref().and_then(|b| b.progress().end) {
                Some(End::Authorize(hash)) => FireState::Authorize(hash),
                _ => FireState::Idle,
            }
        }
    }

    /// The person asked for a test fire: the question is put, once the limits and the interlocks of the settings allow it.
    pub fn fire_ask(&mut self) -> bool {
        if !self.fire_offered() || self.fire_blocked() || self.fire_running() {
            return false;
        }
        let t = self.settings.test_fire;
        if let Err(e) = server::check_test_fire(t.power_percent, t.pulse_s, &self.settings) {
            self.status = Status::Failed(e);
            return false;
        }
        self.fire_disarm();
        self.fire.burst = None;
        self.fire.asking = true;
        true
    }

    /// The limits and the interlocks of the settings as they are now: when they no longer allow a test fire, the reason is told.
    fn fire_still_allowed(&mut self) -> bool {
        let t = self.settings.test_fire;
        match server::check_test_fire(t.power_percent, t.pulse_s, &self.settings) {
            Ok(()) => true,
            Err(e) => {
                self.status = Status::Failed(e);
                false
            }
        }
    }

    /// The person confirmed: the next press of the button fires.
    pub fn fire_confirm(&mut self) {
        if std::mem::take(&mut self.fire.asking) && self.fire_still_allowed() {
            self.fire.armed = Some(Instant::now());
        }
    }

    /// The person authorises the job they were shown: the next press starts jobs of that hash and no other.
    pub fn fire_authorize(&mut self) {
        let FireState::Authorize(hash) = self.fire_state() else {
            return;
        };
        self.fire.burst = None;
        self.fire.approved = Some(hash);
        self.fire.armed = Some(Instant::now());
    }

    /// The button is let go: no further pulse is sent.
    pub fn fire_release(&mut self) {
        if let Some(b) = &self.fire.burst {
            b.release();
        }
    }

    /// Lets go and takes the confirmation and the authorization back: when the window loses the keyboard or is closed, when a program is sent, when the machine is stopped and when
    /// other settings are read.
    pub fn fire_disarm(&mut self) {
        self.fire_release();
        self.fire.asking = false;
        self.fire.armed = None;
        self.fire.approved = None;
        if matches!(self.fire_state(), FireState::Authorize(_)) {
            self.fire.burst = None;
        }
    }

    /// Presses are made over connections of this maker in place of the server of the settings (a server in memory for the tests).
    pub fn fire_over(&mut self, connect: impl Fn() -> server::Conn + Send + 'static) {
        self.fire.connect = Some(Box::new(connect));
    }

    /// The button is held now. It has to be said again and again, sooner than [`crate::testfire::DEADMAN`]: the first time after a confirmation starts to fire.
    pub fn fire_hold(&mut self) {
        if self.fire_running() {
            if self.fire_blocked() || !self.fire_still_allowed() {
                self.fire_release();
            } else if let Some(b) = &self.fire.burst {
                b.keep();
            }
            return;
        }
        if !self.fire_armed() || !self.fire_offered() || self.fire_blocked() {
            return;
        }
        // a stop or an open lid can have been marked since the confirmation
        if !self.fire_still_allowed() {
            self.fire_disarm();
            return;
        }
        self.fire.armed = None;
        let conn = match self.fire.connect.as_ref().map(|c| c()) {
            Some(conn) => conn,
            None => match self.server_client() {
                Some(client) => client.connect_for_fire(),
                None => return,
            },
        };
        let t = self.settings.test_fire;
        let plan = Plan {
            power_pct: t.power_percent,
            pulse_s: t.pulse_s,
            max_hold_s: t.max_hold_s,
        };
        let approved = self.fire.approved.take();
        self.fire.burst = Some(Burst::start(conn, plan, approved.as_deref()));
    }

    /// The pulses the server took of the last press.
    pub fn fire_pulses(&self) -> u32 {
        self.fire.burst.as_ref().map_or(0, |b| b.progress().pulses)
    }

    /// Why the last press ended.
    pub fn fire_end(&self) -> Option<End> {
        self.fire.burst.as_ref().and_then(|b| b.progress().end)
    }

    /// What is told of the last press, in the language of the window.
    pub fn fire_message(&self) -> Option<String> {
        let lang = self.lang;
        Some(match self.fire_end()? {
            End::LetGo => Msg::TestFireEnded.tr(lang).to_string(),
            End::TimeUp => fill(
                Msg::TestFireTimeUp.tr(lang),
                &[&self.settings.test_fire.max_hold_s.to_string()],
            ),
            End::Authorize(_) => return None,
            End::NotFired => Msg::TestFireNotFired.tr(lang).to_string(),
            End::Failed(why) => fill(Msg::TestFireFailed.tr(lang), &[&why]),
            End::Unconfirmed { job, .. } => fill(Msg::TestFireUnconfirmed.tr(lang), &[&job]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::server::sim::{LaserSim, JOB_HASH};
    use crate::vconfig;
    use eh3d_serverclient as sc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    /// The stand-in of the server behind a cable that can be pulled.
    struct Cable {
        sim: LaserSim,
        cut: Arc<AtomicBool>,
    }

    impl sc::Transport for Cable {
        fn send(&self, r: &sc::Request) -> Result<sc::Reply, sc::TransportError> {
            if self.cut.load(Ordering::SeqCst) {
                return Ok(sc::Reply {
                    status: 500,
                    body: String::new(),
                });
            }
            sc::Transport::send(&self.sim, r)
        }
    }

    fn window(sim: &LaserSim) -> (Window, Arc<AtomicBool>) {
        let mut w = Window::new(Lang::En);
        w.settings = vconfig::parse(
            "[server]\nserver_address = 10.0.0.2:18200\nserver_token = op\nserver_machine = laser-1\n[test_fire]\nbutton = on\npulse_s = 0.05\n",
        )
        .unwrap();
        let cut = Arc::new(AtomicBool::new(false));
        let (sim, pulled) = (sim.clone(), cut.clone());
        w.fire_over(move || {
            let mut link = sc::Settings::default();
            link.set("server_address", "10.0.0.2:18200").unwrap();
            link.set("server_token", "op").unwrap();
            link.set("server_machine", "laser-1").unwrap();
            link.set("server_retries", "0").unwrap();
            let cable = Cable {
                sim: sim.clone(),
                cut: pulled.clone(),
            };
            server::Conn::over(
                sc::Client::new(link, Box::new(cable)),
                "laser-1",
                sc::Lang::En,
            )
        });
        (w, cut)
    }

    /// Holds the button until `enough` or, at the most, for three seconds.
    fn hold(w: &mut Window, enough: impl Fn(&Window) -> bool) {
        let begun = Instant::now();
        while !enough(w) && begun.elapsed() < Duration::from_secs(3) {
            w.fire_hold();
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(enough(w), "{:?} {:?}", w.fire_state(), w.fire_end());
    }

    /// Waits, with the button not held, for the press to be over, and looks that nothing more is fired afterwards.
    fn over_and_quiet(w: &Window, sim: &LaserSim) {
        let begun = Instant::now();
        while w.fire_end().is_none() && begun.elapsed() < Duration::from_secs(6) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(w.fire_end().is_some(), "the press did not end");
        let fired = sim.fires().len();
        std::thread::sleep(Duration::from_millis(250));
        assert_eq!(sim.fires().len(), fired, "it went on firing");
    }

    fn arm(w: &mut Window) {
        assert!(w.fire_ask());
        w.fire_confirm();
    }

    #[test]
    fn the_test_fire_button_is_off_unless_the_settings_of_the_person_turn_it_on() {
        let plain = vconfig::Settings::default();
        assert!(!plain.test_fire.button);
        assert_eq!(plain.test_fire.power_percent, 1.0);
        let sim = LaserSim::new("op", "adm");
        let (mut w, _) = window(&sim);
        w.settings.test_fire.button = false;
        assert!(!w.fire_offered());
        assert!(!w.fire_ask());
        w.fire_confirm();
        w.fire_hold();
        assert_eq!(w.fire_state(), FireState::Idle);
        assert!(sim.seen().is_empty());
        // a project cannot turn it on, nor make it burn harder
        let theirs = vconfig::parse("[test_fire]\nbutton = on\npower_percent = 10\n").unwrap();
        let kept = crate::suitewin::keep_my_limits(&plain, theirs);
        assert_eq!(kept.test_fire, plain.test_fire);
    }

    #[test]
    fn nothing_is_fired_without_the_confirmation_and_one_confirmation_is_good_for_one_press() {
        let sim = LaserSim::new("op", "adm");
        let (mut w, _) = window(&sim);
        w.fire_hold();
        assert!(w.fire_ask());
        w.fire_hold();
        assert_eq!(w.fire_state(), FireState::Asking);
        assert!(sim.seen().is_empty());
        w.fire_confirm();
        hold(&mut w, |w| w.fire_pulses() >= 2);
        w.fire_release();
        over_and_quiet(&w, &sim);
        let fired = sim.fires().len();
        w.fire_hold();
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(sim.fires().len(), fired);
    }

    #[test]
    fn a_stop_or_an_open_lid_marked_after_the_confirmation_fires_nothing() {
        use crate::guard::{Enclosure, Estop};
        let sim = LaserSim::new("op", "adm");
        let (mut w, _) = window(&sim);
        arm(&mut w);
        w.settings.interlocks.estop = Estop::Pressed;
        w.fire_hold();
        assert_eq!(w.fire_state(), FireState::Idle);
        assert!(matches!(w.status, Status::Failed(_)), "{:?}", w.status);
        // releasing the stop does not bring the old confirmation back
        w.settings.interlocks.estop = Estop::Released;
        w.fire_hold();
        assert_eq!(w.fire_state(), FireState::Idle);
        // the lid opened between the question and the confirmation
        assert!(w.fire_ask());
        w.settings.interlocks.require_enclosure = true;
        w.settings.interlocks.enclosure = Enclosure::Open;
        w.fire_confirm();
        assert_eq!(w.fire_state(), FireState::Idle);
        std::thread::sleep(Duration::from_millis(100));
        assert!(sim.seen().is_empty(), "{:?}", sim.seen());
        // and one marked while the button is held ends the press
        w.settings.interlocks.enclosure = Enclosure::Closed;
        arm(&mut w);
        hold(&mut w, |w| w.fire_pulses() >= 1);
        w.settings.interlocks.estop = Estop::Pressed;
        w.fire_hold();
        over_and_quiet(&w, &sim);
    }

    #[test]
    fn the_test_fire_goes_on_only_while_the_button_is_held() {
        let sim = LaserSim::new("op", "adm");
        let (mut w, _) = window(&sim);
        arm(&mut w);
        assert!(sim.fires().is_empty(), "a confirmation alone fires nothing");
        hold(&mut w, |w| w.fire_pulses() >= 3);
        assert_eq!(w.fire_state(), FireState::Firing);
        w.fire_release();
        over_and_quiet(&w, &sim);
        assert_eq!(w.fire_end(), Some(End::LetGo));
        assert!(sim.fires().iter().all(|f| *f == (1.0, 0.05)));
    }

    #[test]
    fn a_screen_that_stops_saying_the_button_is_held_ends_the_test_fire() {
        let sim = LaserSim::new("op", "adm");
        let (mut w, _) = window(&sim);
        arm(&mut w);
        w.fire_hold();
        over_and_quiet(&w, &sim);
        assert_eq!(w.fire_end(), Some(End::LetGo));
    }

    #[test]
    fn a_press_has_a_longest_time_however_long_the_button_is_held() {
        let sim = LaserSim::new("op", "adm");
        let (mut w, _) = window(&sim);
        w.settings.test_fire.max_hold_s = 0.5;
        arm(&mut w);
        hold(&mut w, |w| w.fire_end().is_some());
        assert_eq!(w.fire_end(), Some(End::TimeUp));
        assert!((1..=10).contains(&sim.fires().len()), "{:?}", sim.fires());
        w.fire_hold();
        over_and_quiet(&w, &sim);
    }

    #[test]
    fn a_lost_link_ends_the_test_fire() {
        let sim = LaserSim::new("op", "adm");
        let (mut w, cut) = window(&sim);
        arm(&mut w);
        hold(&mut w, |w| w.fire_pulses() >= 2);
        cut.store(true, Ordering::SeqCst);
        hold(&mut w, |w| w.fire_end().is_some());
        assert!(matches!(w.fire_end(), Some(End::Failed(_))));
        cut.store(false, Ordering::SeqCst);
        w.fire_hold();
        over_and_quiet(&w, &sim);
    }

    #[test]
    fn closing_the_window_and_the_emergency_stop_end_the_test_fire() {
        let sim = LaserSim::new("op", "adm");
        let (mut w, _) = window(&sim);
        arm(&mut w);
        hold(&mut w, |w| w.fire_pulses() >= 1);
        drop(w);
        std::thread::sleep(Duration::from_millis(500));
        let fired = sim.fires().len();
        std::thread::sleep(Duration::from_millis(250));
        assert_eq!(sim.fires().len(), fired);

        let (mut w, _) = window(&sim);
        arm(&mut w);
        hold(&mut w, |w| w.fire_pulses() >= 1);
        let other = sim.clone();
        w.server_stop_with(move || {
            server::MachineStop::start_over(move |_| {
                let mut link = sc::Settings::default();
                link.set("server_address", "10.0.0.2:18200").unwrap();
                link.set("server_token", "op").unwrap();
                link.set("server_machine", "laser-1").unwrap();
                server::Conn::over(
                    sc::Client::new(link, Box::new(other.clone())),
                    "laser-1",
                    sc::Lang::En,
                )
            })
        });
        over_and_quiet(&w, &sim);
    }

    #[test]
    fn on_a_real_controller_the_test_fire_waits_for_the_authorization_of_its_job() {
        let sim = LaserSim::new("op", "adm");
        sim.ask_authorizations();
        let (mut w, _) = window(&sim);
        arm(&mut w);
        hold(&mut w, |w| w.fire_end().is_some());
        assert_eq!(w.fire_state(), FireState::Authorize(JOB_HASH.to_string()));
        assert!(sim.fires().is_empty());
        assert!(!sim.seen().iter().any(|r| r.ends_with("/authorize")));
        w.fire_authorize();
        assert_eq!(w.fire_state(), FireState::Armed);
        assert!(
            sim.fires().is_empty(),
            "the authorization alone fires nothing"
        );
        hold(&mut w, |w| w.fire_pulses() >= 2);
        w.fire_release();
        over_and_quiet(&w, &sim);
        assert!(sim.seen().iter().any(|r| r.ends_with("/authorize")));
        assert!(!sim.latched(), "letting go is not an emergency stop");
    }
}
