// =============================================================================
// EH3D-PHOENIX-LASER - src/gui/ribbonwin.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The ribbon inside the window: what it is told of the program, what its buttons do, the emergency stop over everything and the list of what does not exist yet. What each button holds is
//! in `ribbon` and how it is drawn in `ribbonui`. The stop is the first thing of every view; it is turned on only while a job on the server is followed, as the button of the bar at the
//! bottom always was, and it stays in sight in every width of the window, with any window or list over the program.

use eframe::egui::{self, Color32, Rect, RichText, Stroke, Vec2};
use eh3d_dock::menu::DockAction;
use eh3d_dock::texts::Text8;

use super::ribbon::{self, Act, Facts, View, Word};
use super::ribbonui;
use super::{view_lang, App, ACCENT, DANGER, DIM, OK};
use crate::lang::{Lang, Msg};

/// The size of the words of the emergency stop.
const STOP_WORDS: f32 = 15.0;
/// The narrowest the button of the emergency stop is.
const STOP_MIN: f32 = 128.0;

/// What the window keeps for its ribbon between frames.
#[derive(Default)]
pub(super) struct RibbonUi {
    /// The view that is chosen.
    pub(super) view: View,
    /// The room the ribbon kept for the emergency stop in the last frame.
    pub(super) stop_slot: Option<Rect>,
    /// The list of what does not exist yet is on show.
    pub(super) not_yet: bool,
}

impl App {
    /// Chooses a view of the ribbon: the arrangement of panels that goes with it, with its main panel in front.
    pub(super) fn show_view(&mut self, view: View) {
        self.ribbon.view = view;
        self.pending_dock
            .push(DockAction::SwitchWorkspace(view.workspace().to_string()));
        self.pending_dock
            .push(DockAction::ShowPanel(view.front_panel().to_string()));
    }

    /// What decides which buttons the ribbon has now.
    pub(super) fn ribbon_facts(&self) -> Facts {
        Facts {
            view: self.ribbon.view,
            has_work: self.win.has_work(),
            has_done: self.win.done.is_some(),
            has_drawing: self.win.vector.is_some(),
            has_suite: self.win.suite.file.is_some(),
            can_compute: self.win.can_compute(),
            can_export: self.win.can_export(),
            can_send: self.win.can_send(),
            server_active: self.win.server_active(),
            server_held: self.win.server_held(),
            show_travel: self.win.show_travel,
            mode: self.win.mode,
        }
    }

    /// The words of the emergency stop.
    fn stop_words(&self) -> String {
        Msg::ServerStop.tr(self.win.lang).to_uppercase()
    }

    /// What the line under the stop says of the job on the server, and its colour.
    fn job_state(&self) -> (Word, Color32) {
        if self.win.safety_problem() {
            (W_LOCKED, DANGER)
        } else if self.win.server_active() {
            if self.win.server_held() {
                (W_HELD, ACCENT)
            } else {
                (W_RUNNING, OK)
            }
        } else {
            (W_IDLE, DIM)
        }
    }

    /// The ribbon under the menu bar; what is pressed is done at once.
    pub(super) fn ribbon_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let vl = view_lang(self.win.lang);
        let groups = ribbon::groups(&self.ribbon_facts());
        // the stop is as wide as its longest word needs, so that no word of it is cut in two
        let longest = self
            .stop_words()
            .split_whitespace()
            .map(|w| {
                ui.painter()
                    .layout_no_wrap(
                        w.to_string(),
                        egui::FontId::proportional(STOP_WORDS),
                        Color32::PLACEHOLDER,
                    )
                    .size()
                    .x
            })
            .fold(0.0_f32, f32::max);
        let width = (longest + 28.0).max(STOP_MIN);
        let (state, colour) = self.job_state();
        let shown = ribbonui::show(ui, &groups, vl, width, state.get(vl), colour, None);
        self.ribbon.stop_slot = Some(shown.stop_slot);
        if let Some(act) = shown.chosen {
            self.ribbon_act(act, &ctx);
        }
    }

    /// Does what a button of the ribbon asks.
    pub(super) fn ribbon_act(&mut self, act: Act, ctx: &egui::Context) {
        match act {
            Act::Show(view) => self.show_view(view),
            Act::Do(cmd) => self.run_cmd(cmd, ctx),
            Act::Panel(id) => self
                .pending_dock
                .push(DockAction::ShowPanel(id.to_string())),
            Act::Mode(mode) => self.win.set_mode(mode),
            Act::Language(l) => {
                if let Some(lang) = Lang::from_code(l.code()) {
                    self.win.lang = lang;
                }
            }
            Act::Tool(tool) => self.tools.open(tool),
            Act::Pause => self.win.server_pause(),
            Act::Resume => self.win.server_resume(),
            Act::Travel => self.win.show_travel = !self.win.show_travel,
            Act::NotYet => self.ribbon.not_yet = !self.ribbon.not_yet,
        }
    }

    /// The button of the emergency stop, drawn above everything (the windows, the floating panels and the lists) in the room the ribbon kept for it, first in every view. It is pressed only
    /// while a job on the server is followed.
    pub(super) fn stop_button(&mut self, ctx: &egui::Context) {
        self.stop_warning(ctx);
        let Some(slot) = self.ribbon.stop_slot.filter(|s| s.is_positive()) else {
            return;
        };
        let enabled = self.win.server_can_stop();
        let words = self.stop_words();
        let clicked = egui::Area::new(egui::Id::unique("emergency-stop"))
            .order(egui::Order::Tooltip)
            .fixed_pos(slot.min)
            .constrain(false)
            .show(ctx, |ui| {
                let widgets = &mut ui.visuals_mut().widgets;
                widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::WHITE);
                widgets.hovered.bg_stroke = Stroke::new(3.0, Color32::WHITE);
                widgets.active.bg_stroke = Stroke::new(4.5, Color32::WHITE);
                widgets.active.expansion = -2.0;
                ui.spacing_mut().button_padding = Vec2::new(6.0, 4.0);
                let text = RichText::new(words)
                    .strong()
                    .size(STOP_WORDS)
                    .color(Color32::WHITE);
                ui.add_enabled_ui(enabled, |ui| {
                    ui.add_sized(slot.size(), egui::Button::new(text).wrap().fill(DANGER))
                        .clicked()
                })
                .inner
            })
            .inner;
        if clicked {
            // with no job followed, what the machine answers is read in the section of the server
            self.server_open |= !self.win.server_active();
            self.win.server_stop();
        }
    }

    /// The warning of a stop that has not arrived, large and above everything, whatever panel is open. It also keeps the window drawing while a job is followed, so that the warning
    /// shows without a click.
    fn stop_warning(&mut self, ctx: &egui::Context) {
        if !self.win.server_active() && !self.win.server_stop_pending() {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(300));
        // the question about closing says the same and must not be covered
        if self.leave_asking || !self.win.server_stop_unanswered() {
            return;
        }
        let words = crate::lang::Msg::ServerStopUnanswered.tr(self.win.lang);
        let width = (ctx.content_rect().width() - 40.0).clamp(120.0, 640.0);
        egui::Area::new(egui::Id::unique("stop-unanswered"))
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(DANGER)
                    .inner_margin(16)
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.label(
                            RichText::new(words)
                                .strong()
                                .size(22.0)
                                .color(Color32::WHITE),
                        );
                    });
            });
    }

    /// The list of what does not exist yet, all of it turned off.
    pub(super) fn not_yet_window(&mut self, ctx: &egui::Context) {
        if !self.ribbon.not_yet {
            return;
        }
        let vl = view_lang(self.win.lang);
        let mut close = false;
        egui::Window::new(ribbon::W_NOT_YET_TITLE.get(vl))
            .id(egui::Id::unique("not-yet"))
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_max_width(520.0);
                ui.label(ribbon::W_NOT_YET_HINT.get(vl));
                ui.add_space(6.0);
                ui.add_enabled_ui(false, |ui| {
                    for line in ribbon::NOT_YET {
                        ui.add(egui::Button::new(line.get(vl)).wrap());
                    }
                });
                ui.add_space(6.0);
                close = ui.button(ribbon::W_CLOSE.get(vl)).clicked();
            });
        if close {
            self.ribbon.not_yet = false;
        }
    }
}

// the line under the stop
const W_IDLE: Word = Text8([
    "Idle", "Libre", "Libero", "Bereit", "Libre", "Livre", "空闲", "待機",
]);
const W_RUNNING: Word = Text8([
    "Job running",
    "Trabajo en marcha",
    "Lavoro in corso",
    "Auftrag läuft",
    "Travail en cours",
    "Trabalho em curso",
    "作业运行中",
    "ジョブ実行中",
]);
const W_HELD: Word = Text8([
    "Job held",
    "Trabajo detenido",
    "Lavoro sospeso",
    "Auftrag angehalten",
    "Travail suspendu",
    "Trabalho suspenso",
    "作业已暂停",
    "ジョブ停止中",
]);
const W_LOCKED: Word = Text8([
    "Interlock",
    "Enclavamiento",
    "Interblocco",
    "Verriegelung",
    "Verrouillage",
    "Bloqueio de segurança",
    "联锁",
    "インターロック",
]);

#[cfg(test)]
mod tests {
    use super::super::ribbon::Tool;
    use super::*;
    use crate::server;
    use crate::window::{Key, Mode};

    const SIZE: Vec2 = Vec2::new(1400.0, 800.0);

    fn input(events: Vec<egui::Event>, size: Vec2) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        }
    }

    fn frame(ctx: &egui::Context, app: &mut App) {
        ctx.run_ui(input(Vec::new(), SIZE), |ui| {
            app.ribbon_bar(ui);
            app.stop_button(ui.ctx());
            app.not_yet_window(ui.ctx());
        })
        .drop_without_applying_deltas();
    }

    fn click(ctx: &egui::Context, app: &mut App, at: egui::Pos2) {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for events in [
            vec![egui::Event::PointerMoved(at)],
            vec![button(true)],
            vec![button(false)],
        ] {
            ctx.run_ui(input(events, SIZE), |ui| {
                app.ribbon_bar(ui);
                app.stop_button(ui.ctx());
                app.not_yet_window(ui.ctx());
            })
            .drop_without_applying_deltas();
        }
    }

    fn follower(sim: &server::sim::LaserSim) -> impl FnOnce(&str, &str) -> server::Follow {
        let sim = sim.clone();
        move |name, gcode| {
            let mut link = eh3d_serverclient::Settings::default();
            link.set("server_address", "10.0.0.2:18200").unwrap();
            link.set("server_token", "op").unwrap();
            link.set("server_machine", "laser-1").unwrap();
            link.set("server_retries", "0").unwrap();
            let conn = server::Conn::over(
                eh3d_serverclient::Client::new(link, Box::new(sim)),
                "laser-1",
                eh3d_serverclient::Lang::En,
            );
            server::Follow::start_over(conn, name.to_string(), gcode.to_string())
        }
    }

    fn wait_for(app: &App, what: impl Fn(&crate::window::Window) -> bool) {
        for _ in 0..400 {
            if what(&app.win) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        panic!(
            "the server job did not get there: {:?}",
            app.win.server_lines()
        );
    }

    /// An application with a long job on the server that is held, so that the stop has something to stop.
    fn with_held_job(sim: &server::sim::LaserSim) -> App {
        let mut app = App::build(Lang::En, None, false);
        app.win.set_mode(Mode::Text);
        app.win
            .set_words("AB CD EF GH IJ KL MN OP QR ST UV WX YZ 01 23 45 67 89".to_string());
        let at = app
            .win
            .fields
            .iter()
            .position(|f| f.key == Key::TextMaxMinutes)
            .unwrap();
        app.win.set_field(at, "1000".to_string());
        assert!(app.win.send_with(follower(sim)), "{:?}", app.win.status);
        app.win.server_pause();
        wait_for(&app, |w| w.server_held());
        app
    }

    #[test]
    fn the_emergency_stop_is_first_in_every_view_and_language_and_is_off_without_a_job() {
        for view in View::ALL {
            for lang in [Lang::En, Lang::Es, Lang::De, Lang::Ja, Lang::Pt] {
                let mut app = App::build(lang, None, false);
                app.show_view(view);
                // a window over the program and the list of what is not there yet, both open
                app.ribbon.not_yet = true;
                let ctx = egui::Context::default();
                for _ in 0..4 {
                    frame(&ctx, &mut app);
                }
                let slot = app
                    .ribbon
                    .stop_slot
                    .expect("the ribbon kept room for the stop");
                assert!(slot.is_positive(), "{view:?} {lang:?}");
                // first: at the left end of the ribbon
                assert!(slot.left() < 60.0, "{view:?} {lang:?}: {slot:?}");
                // no job: pressing it does nothing and the job state stays free
                click(&ctx, &mut app, slot.center());
                assert!(!app.win.server_active(), "{view:?} {lang:?}");
                assert_eq!(app.job_state().0, W_IDLE);
            }
        }
    }

    #[test]
    fn the_emergency_stop_stops_the_job_with_a_window_and_the_list_open() {
        for view in View::ALL {
            // a machine of its own for every view: a stop latches it
            let sim = server::sim::LaserSim::new("op", "adm");
            let mut app = with_held_job(&sim);
            app.show_view(view);
            app.ribbon.not_yet = true;
            app.tools.open(Tool::Live);
            let ctx = egui::Context::default();
            for _ in 0..4 {
                frame(&ctx, &mut app);
            }
            let slot = app.ribbon.stop_slot.expect("room for the stop");
            assert!(slot.left() < 60.0, "{view:?}: {slot:?}");
            assert_eq!(app.job_state().0, W_HELD);
            click(&ctx, &mut app, slot.center());
            wait_for(&app, |w| !w.server_active());
            assert!(sim.latched(), "{view:?}");
        }
    }

    #[test]
    fn the_buttons_do_what_they_say() {
        let ctx = egui::Context::default();
        let mut app = App::build(Lang::En, None, false);
        app.ribbon_act(Act::Mode(Mode::Qr), &ctx);
        assert_eq!(app.win.mode, Mode::Qr);
        let travel = app.win.show_travel;
        app.ribbon_act(Act::Travel, &ctx);
        assert_eq!(app.win.show_travel, !travel);
        app.ribbon_act(Act::Language(eh3d_view::texts::Lang::De), &ctx);
        assert_eq!(app.win.lang, Lang::De);
        app.ribbon_act(Act::Tool(Tool::Journal), &ctx);
        app.ribbon_act(Act::Tool(Tool::Presets), &ctx);
        assert!(app.tools.journal && app.tools.presets && !app.tools.live);
        app.ribbon_act(Act::NotYet, &ctx);
        assert!(app.ribbon.not_yet);
        app.ribbon_act(Act::NotYet, &ctx);
        assert!(!app.ribbon.not_yet);
        // a view brings its arrangement and its main panel
        app.pending_dock.clear();
        app.ribbon_act(Act::Show(View::Run), &ctx);
        assert_eq!(app.ribbon.view, View::Run);
        assert_eq!(app.pending_dock.len(), 2);
    }

    #[test]
    fn pause_and_resume_of_the_ribbon_hold_and_free_the_job() {
        let ctx = egui::Context::default();
        let sim = server::sim::LaserSim::new("op", "adm");
        // the job must not end by itself between the resume and the pause
        sim.slow_jobs();
        let mut app = with_held_job(&sim);
        let facts = app.ribbon_facts();
        assert!(facts.server_active && facts.server_held);
        app.ribbon_act(Act::Resume, &ctx);
        wait_for(&app, |w| !w.server_held());
        app.ribbon_act(Act::Pause, &ctx);
        wait_for(&app, |w| w.server_held());
        app.win.server_stop();
        wait_for(&app, |w| !w.server_active());
    }

    /// Every word of the ribbon is drawn whole at every width and in every language of the window, and no two buttons write over one another.
    #[test]
    fn the_ribbon_cuts_nothing_in_a_narrow_window() {
        for lang in Lang::ALL {
            let mut app = App::build(lang, None, false);
            for view in View::ALL {
                app.ribbon.view = view;
                for width in [760.0, 900.0, 1000.0, 1280.0, 1920.0] {
                    let size = Vec2::new(width, 600.0);
                    let screen = Rect::from_min_size(egui::Pos2::ZERO, size);
                    let ctx = egui::Context::default();
                    for _ in 0..3 {
                        ctx.run_ui(input(Vec::new(), size), |ui| app.ribbon_bar(ui))
                            .drop_without_applying_deltas();
                    }
                    let out = ctx.run_ui(input(Vec::new(), size), |ui| app.ribbon_bar(ui));
                    let vl = view_lang(lang);
                    let texts: Vec<(&str, Rect, Rect)> = out
                        .shapes
                        .iter()
                        .filter_map(|c| match &c.shape {
                            egui::Shape::Text(t) => Some((
                                t.galley.text(),
                                c.shape.visual_bounding_rect(),
                                c.clip_rect.intersect(screen),
                            )),
                            _ => None,
                        })
                        .collect();
                    let groups = ribbon::groups(&app.ribbon_facts());
                    let mut labels: Vec<&str> = Vec::new();
                    for g in &groups {
                        for item in &g.items {
                            labels.push(item.label.get(vl));
                        }
                    }
                    for word in &labels {
                        let found: Vec<_> = texts.iter().filter(|t| t.0 == *word).collect();
                        assert!(
                            !found.is_empty(),
                            "{lang:?} {view:?} {width}: {word} is not drawn"
                        );
                        for (_, place, room) in found {
                            assert!(
                                room.expand(1.0).contains_rect(*place),
                                "{lang:?} {view:?} {width}: {word} is cut: {place:?} in {room:?}"
                            );
                        }
                    }
                    // no two words of the buttons lie over one another
                    let shown: Vec<&(&str, Rect, Rect)> =
                        texts.iter().filter(|t| labels.contains(&t.0)).collect();
                    for (i, a) in shown.iter().enumerate() {
                        for b in &shown[i + 1..] {
                            assert!(
                                !a.1.shrink(0.5).intersects(b.1.shrink(0.5)),
                                "{lang:?} {view:?} {width}: {} lies over {}",
                                a.0,
                                b.0
                            );
                        }
                    }
                    drop(texts);
                    out.drop_without_applying_deltas();
                }
            }
        }
    }
}
