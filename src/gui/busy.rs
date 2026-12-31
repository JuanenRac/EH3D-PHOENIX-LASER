// =============================================================================
// EH3D-PHOENIX-LASER - src/gui/busy.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Long work while a job runs on the server. The window goes to a thread of its own with the work and comes back with it; meanwhile the screen holds only the stop, which does not
//! depend on the window: the thread that follows the job sends it. With no job running the work is done in place, as always.

use super::*;
use crate::server;
use std::sync::mpsc::{channel, Receiver};

// the window has to be able to go to the thread of the work
const _: fn() = || {
    fn send<T: Send>() {}
    send::<Window>();
};

/// What is done with the window once the work is over, told whether it went well.
type Then = Box<dyn FnOnce(&mut App, bool)>;

/// Work that is being done off the screen.
pub(super) struct Busy {
    back: Receiver<(Window, bool)>,
    then: Then,
    lang: Lang,
    pub(super) stop: Option<server::StopHandle>,
}

impl App {
    /// Does `work` on the window, and `then` after it: in place, or on a thread of its own while a job runs.
    pub(super) fn off_ui(
        &mut self,
        work: impl FnOnce(&mut Window) -> bool + Send + 'static,
        then: impl FnOnce(&mut App, bool) + 'static,
    ) {
        if !self.win.server_active() {
            let ok = work(&mut self.win);
            then(self, ok);
            return;
        }
        let lang = self.win.lang;
        let stop = self.win.server_stopper();
        let mut win = std::mem::replace(&mut self.win, Window::new(lang));
        let (send, back) = channel();
        std::thread::spawn(move || {
            // the window comes back also when the work fails badly: it holds the job that is followed
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&mut win)));
            let _ = send.send((win, done.unwrap_or(false)));
        });
        self.busy = Some(Busy {
            back,
            then: Box::new(then),
            lang,
            stop,
        });
    }

    /// One frame while the work is off the screen.
    pub(super) fn busy_frame(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let Some(busy) = self.busy.take() else {
            return;
        };
        if let Ok((win, ok)) = busy.back.try_recv() {
            self.win = win;
            (busy.then)(self, ok);
            ctx.request_repaint();
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let mut stop = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F12));
        let unanswered = busy
            .stop
            .as_ref()
            .is_some_and(server::StopHandle::unanswered);
        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                let words = egui::RichText::new(Msg::ServerStop.tr(busy.lang).to_uppercase())
                    .strong()
                    .size(28.0)
                    .color(egui::Color32::WHITE);
                stop |= ui.add(egui::Button::new(words).fill(DANGER)).clicked();
                ui.add_space(20.0);
                ui.spinner();
                ui.label(Msg::Working.tr(busy.lang));
                if unanswered {
                    let words = egui::RichText::new(Msg::ServerStopUnanswered.tr(busy.lang));
                    ui.label(words.strong().size(22.0).color(DANGER));
                }
            });
        });
        if stop {
            if let Some(handle) = &busy.stop {
                handle.stop();
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        self.busy = Some(busy);
    }
}
