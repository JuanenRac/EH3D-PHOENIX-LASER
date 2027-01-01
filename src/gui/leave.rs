// =============================================================================
// EH3D-PHOENIX-LASER - src/gui/leave.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Closing the window while a job is followed on the server, or while a stop has not arrived. The stop is sent again only as long as the program runs, so the close box of the window
//! and Quit are held and the person chooses to keep waiting or to leave. A job with no stop asked for goes on without this window, so the person chooses to stop it, to leave it running
//! or not to close.

use super::*;
use eframe::egui::ViewportCommand;

impl App {
    /// Takes the close box and Quit of this frame and draws the question.
    pub(super) fn leave_tick(&mut self, ctx: &egui::Context) {
        // the window of a picture closes by itself
        if self.shot.is_some() {
            return;
        }
        let pending = self.win.server_stop_pending();
        let running = self.win.server_active();
        if ctx.input(|i| i.viewport().close_requested()) {
            self.win.fire_disarm();
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.leaving {
            if pending || running {
                self.leave_asking = true;
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                // the question has to be seen, also when the window was minimised
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            } else {
                self.leaving = true;
            }
        }
        // the job is known to have ended and no stop is on its way: there is nothing left to ask, and the window stays
        if !pending && !running {
            self.leave_asking = false;
        }
        self.leave_window(ctx);
    }

    /// The question is put away; the window stays and the stop goes on being sent.
    pub(super) fn leave_wait(&mut self) {
        self.leave_asking = false;
    }

    /// The window closes although the stop has not arrived.
    pub(super) fn leave_anyway(&mut self, ctx: &egui::Context) {
        self.leave_asking = false;
        self.leaving = true;
        ctx.send_viewport_cmd(ViewportCommand::Close);
        ctx.request_repaint();
    }

    fn leave_window(&mut self, ctx: &egui::Context) {
        if !self.leave_asking {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        let lang = self.win.lang;
        let mut wait = false;
        let mut anyway = false;
        let mut stop = false;
        let pending = self.win.server_stop_pending();
        egui::Window::new(Msg::LeaveTitle.tr(lang))
            .id(egui::Id::unique("leave"))
            // over the frame, as the stop button is
            .order(egui::Order::Tooltip)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(440.0);
                let asked = if pending {
                    Msg::LeavePending
                } else {
                    Msg::LeaveRunningAsk
                };
                let words = egui::RichText::new(asked.tr(lang)).color(DANGER);
                ui.add(egui::Label::new(words).wrap());
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if pending {
                        wait = ui.button(Msg::LeaveWait.tr(lang)).clicked();
                        anyway = ui.button(Msg::LeaveAnyway.tr(lang)).clicked();
                    } else {
                        stop = ui.button(Msg::LeaveStop.tr(lang)).clicked();
                        anyway = ui.button(Msg::LeaveRunning.tr(lang)).clicked();
                        wait = ui.button(Msg::LeaveKeep.tr(lang)).clicked();
                    }
                });
            });
        if stop {
            self.win.server_stop();
        } else if wait {
            self.leave_wait();
        } else if anyway {
            self.leave_anyway(ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Shell;
    use super::*;
    use crate::server::{self, sim::LaserSim};
    use crate::window::Mode;
    use eh3d_serverclient as sc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    /// The stand-in of the server, which answers the stop of a job with a failure while the switch is on.
    struct NoStop {
        sim: LaserSim,
        on: Arc<AtomicBool>,
    }

    impl sc::Transport for NoStop {
        fn send(&self, r: &sc::Request) -> Result<sc::Reply, sc::TransportError> {
            if self.on.load(Ordering::SeqCst) && r.method == "POST" && r.path.contains("/cancel") {
                return Ok(sc::Reply {
                    status: 500,
                    body: "{\"error\":\"internal\",\"detail\":\"\"}".to_string(),
                });
            }
            sc::Transport::send(&self.sim, r)
        }
    }

    /// One frame of the whole window, with the close box pressed or not; what the window asked of the system.
    fn frame(s: &mut Shell, ctx: &egui::Context, close_box: bool) -> Vec<ViewportCommand> {
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 800.0))),
            ..Default::default()
        };
        if close_box {
            input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .events
                .push(egui::ViewportEvent::Close);
        }
        let out = ctx.run_ui(input, |ui| s.draw(ui));
        let commands = out
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map(|v| v.commands.clone())
            .unwrap_or_default();
        out.drop_without_applying_deltas();
        commands
    }

    /// A window that follows a job on a server in memory, held so that it does not end; while the switch is on a stop does not arrive.
    fn following() -> (Shell, egui::Context, Arc<AtomicBool>) {
        let sim = LaserSim::new("op", "adm");
        sim.slow_jobs();
        let refusing = Arc::new(AtomicBool::new(true));
        let transport = NoStop {
            sim,
            on: refusing.clone(),
        };
        let mut app = App::build(Lang::En, None, false);
        app.win.set_mode(Mode::Text);
        app.win.set_words("OK".to_string());
        assert!(app.win.send_with(|name, gcode| {
            let mut link = sc::Settings::default();
            link.set("server_address", "10.0.0.2:18200").unwrap();
            link.set("server_token", "op").unwrap();
            link.set("server_machine", "laser-1").unwrap();
            link.set("server_retries", "0").unwrap();
            let conn = server::Conn::over(
                sc::Client::new(link, Box::new(transport)),
                "laser-1",
                sc::Lang::En,
            );
            server::Follow::start_over(conn, name.to_string(), gcode.to_string())
        }));
        app.win.server_pause();
        wait_for(&app, |a| a.win.server_held());
        (Shell::new(app), egui::Context::default(), refusing)
    }

    fn wait_for(app: &App, what: impl Fn(&App) -> bool) {
        for _ in 0..400 {
            if what(app) {
                return;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        panic!(
            "the server job did not get there: {:?}",
            app.win.server_lines()
        );
    }

    #[test]
    fn the_close_box_asks_while_the_stop_has_not_arrived_and_the_window_stays_open() {
        let (mut s, ctx, _refusing) = following();
        s.app.borrow_mut().win.server_stop();
        let asked = frame(&mut s, &ctx, true);
        assert!(asked.contains(&ViewportCommand::CancelClose), "{asked:?}");
        assert!(s.app.borrow().leave_asking);
        for lang in [
            Lang::En,
            Lang::Es,
            Lang::It,
            Lang::De,
            Lang::Fr,
            Lang::Pt,
            Lang::Zh,
            Lang::Ja,
        ] {
            s.app.borrow_mut().win.lang = lang;
            let shown = frame(&mut s, &ctx, false);
            assert!(!shown.contains(&ViewportCommand::Close), "{shown:?}");
        }
        // keep waiting: the question goes, the window stays and the next close asks again
        s.app.borrow_mut().leave_wait();
        assert!(!frame(&mut s, &ctx, false).contains(&ViewportCommand::Close));
        assert!(!s.app.borrow().leave_asking);
        assert!(frame(&mut s, &ctx, true).contains(&ViewportCommand::CancelClose));
        // leave anyway
        s.app.borrow_mut().leave_anyway(&ctx);
        let after = frame(&mut s, &ctx, true);
        assert!(!after.contains(&ViewportCommand::CancelClose), "{after:?}");
    }

    #[test]
    fn once_the_stop_arrives_the_question_goes_and_the_window_stays() {
        let (mut s, ctx, refusing) = following();
        s.app.borrow_mut().win.server_stop();
        frame(&mut s, &ctx, true);
        assert!(s.app.borrow().leave_asking);
        refusing.store(false, Ordering::SeqCst);
        wait_for(&s.app.borrow(), |a| !a.win.server_stop_pending());
        let after = frame(&mut s, &ctx, false);
        assert!(!after.contains(&ViewportCommand::Close), "{after:?}");
        assert!(!s.app.borrow().leave_asking);
        assert!(!frame(&mut s, &ctx, true).contains(&ViewportCommand::CancelClose));
    }

    #[test]
    fn the_close_box_asks_while_a_job_runs_on_the_server_and_it_can_be_left_running() {
        let (mut s, ctx, _refusing) = following();
        assert!(s.app.borrow().win.server_active());
        let asked = frame(&mut s, &ctx, true);
        assert!(asked.contains(&ViewportCommand::CancelClose), "{asked:?}");
        assert!(s.app.borrow().leave_asking);
        // not closing puts the question away
        s.app.borrow_mut().leave_wait();
        assert!(!frame(&mut s, &ctx, false).contains(&ViewportCommand::Close));
        assert!(!s.app.borrow().leave_asking);
        // leaving the job running closes the window and sends no stop
        assert!(frame(&mut s, &ctx, true).contains(&ViewportCommand::CancelClose));
        s.app.borrow_mut().leave_anyway(&ctx);
        let after = frame(&mut s, &ctx, true);
        assert!(!after.contains(&ViewportCommand::CancelClose), "{after:?}");
        assert!(!s.app.borrow().win.server_stop_pending());
    }

    #[test]
    fn a_project_opened_over_work_is_asked_for_first() {
        let mut app = App::build(Lang::En, None, false);
        app.win.set_mode(Mode::Text);
        app.win.set_words("OK".to_string());
        assert!(app.win.compute());
        app.open_path(std::path::Path::new("another.eh3d"));
        assert!(app.replace_ask.is_some());
        // the work is still there
        assert!(app.win.done.is_some());
    }

    #[test]
    fn a_long_work_while_a_job_runs_leaves_the_stop_on_the_screen() {
        let (mut s, ctx, refusing) = following();
        refusing.store(false, Ordering::SeqCst);
        let (go, wait) = std::sync::mpsc::channel::<()>();
        s.app.borrow_mut().off_ui(
            move |win| {
                let _ = wait.recv();
                win.compute()
            },
            |_, _| (),
        );
        assert!(s.app.borrow().busy.is_some());
        let asked = frame(&mut s, &ctx, true);
        assert!(asked.contains(&ViewportCommand::CancelClose), "{asked:?}");
        // the stop goes out while the work is still going on
        s.app
            .borrow()
            .busy
            .as_ref()
            .unwrap()
            .stop
            .as_ref()
            .unwrap()
            .stop();
        frame(&mut s, &ctx, false);
        go.send(()).unwrap();
        for _ in 0..400 {
            frame(&mut s, &ctx, false);
            if s.app.borrow().busy.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(s.app.borrow().busy.is_none());
        wait_for(&s.app.borrow(), |a| !a.win.server_active());
    }

    #[test]
    fn a_followed_job_is_asked_after_with_no_panel_on_the_screen() {
        let (s, ctx, _refusing) = following();
        let mut delay = Duration::MAX;
        for _ in 0..4 {
            let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                s.app.borrow_mut().frame_start(ui.ctx());
            });
            delay = out.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            out.drop_without_applying_deltas();
        }
        assert!(delay <= Duration::from_millis(300), "{delay:?}");
    }
}
