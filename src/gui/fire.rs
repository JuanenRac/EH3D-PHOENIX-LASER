// =============================================================================
// EH3D-PHOENIX-LASER - src/gui/fire.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The test fire in the panel of the server: a button that asks first, and then a button that fires only while the pointer holds it down. Every frame that it is not held it is let go, and a
//! screen that draws no frame says nothing, which lets go as well.

use super::*;
use crate::winfire::FireState;

impl App {
    pub(super) fn fire_controls(&mut self, ui: &mut egui::Ui) {
        if !self.win.fire_offered() {
            return;
        }
        let lang = self.win.lang;
        let t = self.win.settings.test_fire;
        let state = self.win.fire_state();
        ui.separator();
        match &state {
            FireState::Idle => {
                let button = egui::Button::new(Msg::TestFireButton.tr(lang));
                if ui.add_enabled(!self.win.fire_blocked(), button).clicked() {
                    self.win.fire_ask();
                }
            }
            FireState::Asking => {
                let words = fill(
                    Msg::TestFireAsk.tr(lang),
                    &[&t.power_percent.to_string(), &t.max_hold_s.to_string()],
                );
                ui.label(egui::RichText::new(words).color(DANGER));
                ui.horizontal(|ui| {
                    if ui.button(Msg::TestFireConfirm.tr(lang)).clicked() {
                        self.win.fire_confirm();
                    }
                    if ui.button(Msg::Cancel.tr(lang)).clicked() {
                        self.win.fire_disarm();
                    }
                });
            }
            FireState::Armed | FireState::Firing => self.fire_button(ui, &state),
            FireState::Authorize(hash) => {
                let short: String = hash.chars().take(12).collect();
                let words = fill(Msg::TestFireAuthorizeAsk.tr(lang), &[&short]);
                ui.label(egui::RichText::new(words).color(DANGER));
                ui.horizontal(|ui| {
                    if ui.button(Msg::TestFireAuthorize.tr(lang)).clicked() {
                        self.win.fire_authorize();
                    }
                    if ui.button(Msg::Cancel.tr(lang)).clicked() {
                        self.win.fire_disarm();
                    }
                });
            }
        }
        if let Some(words) = self.win.fire_message() {
            ui.label(words);
        }
    }

    /// The button that is held. Its place and its identity stay the same from the press to the release, and the pointer has to stay on it.
    fn fire_button(&mut self, ui: &mut egui::Ui, state: &FireState) {
        let lang = self.win.lang;
        let firing = *state == FireState::Firing;
        let words = if firing {
            Msg::TestFireFiring
        } else {
            Msg::TestFireHold
        };
        let button = egui::Button::new(egui::RichText::new(words.tr(lang)).color(DANGER))
            .sense(egui::Sense::hover())
            .min_size(Vec2::new(ui.available_width(), 44.0));
        let drawn = ui.add(button);
        let response = ui.interact(
            drawn.rect,
            egui::Id::unique("test-fire-hold"),
            egui::Sense::click_and_drag(),
        );
        self.fire_rect = Some(response.rect);
        let held = response.is_pointer_button_down_on()
            && response.contains_pointer()
            && ui.input(|i| i.focused && i.pointer.primary_down());
        if held {
            self.win.fire_hold();
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(50));
        } else if firing {
            self.win.fire_release();
        }
        if !firing && ui.button(Msg::Cancel.tr(lang)).clicked() {
            self.win.fire_disarm();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::{self, sim::LaserSim};
    use crate::testfire::End;
    use eh3d_serverclient as sc;
    use std::time::Duration;

    /// A window whose settings offer the test fire on a server in memory, confirmed and drawn once.
    fn armed() -> (App, egui::Context, LaserSim) {
        let sim = LaserSim::new("op", "adm");
        let mut app = App::build(Lang::En, None, false);
        app.win.settings = crate::vconfig::parse(
            "[server]\nserver_address = 10.0.0.2:18200\nserver_token = op\nserver_machine = laser-1\n[test_fire]\nbutton = on\npulse_s = 0.05\n",
        )
        .unwrap();
        let other = sim.clone();
        app.win.fire_over(move || {
            let mut link = sc::Settings::default();
            link.set("server_address", "10.0.0.2:18200").unwrap();
            link.set("server_token", "op").unwrap();
            link.set("server_machine", "laser-1").unwrap();
            link.set("server_retries", "0").unwrap();
            server::Conn::over(
                sc::Client::new(link, Box::new(other.clone())),
                "laser-1",
                sc::Lang::En,
            )
        });
        assert!(app.win.fire_ask());
        app.win.fire_confirm();
        let ctx = egui::Context::default();
        frame(&mut app, &ctx, Vec::new(), true);
        (app, ctx, sim)
    }

    fn frame(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>, focused: bool) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 600.0))),
            events,
            focused,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| app.fire_controls(ui))
            .drop_without_applying_deltas();
    }

    fn pointer(at: Pos2, pressed: bool) -> Vec<egui::Event> {
        vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::default(),
            },
        ]
    }

    /// Presses the button and keeps it down until the server took two pulses.
    fn pressed(app: &mut App, ctx: &egui::Context, sim: &LaserSim) -> Pos2 {
        let at = app.fire_rect.expect("the button was not drawn").center();
        frame(app, ctx, pointer(at, true), true);
        for _ in 0..300 {
            frame(app, ctx, Vec::new(), true);
            if sim.fires().len() >= 2 {
                return at;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("nothing was fired: {:?}", app.win.fire_end());
    }

    fn quiet(app: &App, sim: &LaserSim) {
        for _ in 0..300 {
            if app.win.fire_end().is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(app.win.fire_end(), Some(End::LetGo));
        let fired = sim.fires().len();
        std::thread::sleep(Duration::from_millis(250));
        assert_eq!(sim.fires().len(), fired);
    }

    #[test]
    fn the_pointer_holds_the_test_fire_and_letting_go_ends_it() {
        let (mut app, ctx, sim) = armed();
        assert!(sim.fires().is_empty());
        let at = pressed(&mut app, &ctx, &sim);
        frame(&mut app, &ctx, pointer(at, false), true);
        quiet(&app, &sim);
    }

    #[test]
    fn a_window_that_loses_the_keyboard_ends_the_test_fire() {
        let (mut app, ctx, sim) = armed();
        pressed(&mut app, &ctx, &sim);
        frame(&mut app, &ctx, Vec::new(), false);
        quiet(&app, &sim);
    }

    #[test]
    fn a_pointer_that_slides_off_the_button_ends_the_test_fire() {
        let (mut app, ctx, sim) = armed();
        pressed(&mut app, &ctx, &sim);
        let away = egui::Event::PointerMoved(Pos2::new(390.0, 590.0));
        frame(&mut app, &ctx, vec![away], true);
        quiet(&app, &sim);
    }
}
