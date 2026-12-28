// =============================================================================
// EH3D-PHOENIX-LASER - src/gui/camerapanel.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The panel of the camera over the bed. It draws what `wincamera` keeps: a **simulated** picture, or the same seen from straight above, with the edge of the bed and the box of the work over
//! it. The one notice that it is simulated lies in the top right corner of the picture.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, Vec2};

use super::{App, DANGER, DIM};
use crate::wincamera::{word, words};

const BED: Color32 = Color32::from_rgb(0x3d, 0x8b, 0xff);
const WORK: Color32 = Color32::from_rgb(0xff, 0x45, 0x45);

impl App {
    pub(super) fn panel_camera(&mut self, ui: &mut egui::Ui) {
        let lang = self.win.lang;
        self.win.camera_refresh();
        ui.horizontal_wrapped(|ui| {
            if ui.button(word(&words::TAKE, lang)).clicked() {
                self.win.camera_take();
            }
            let above = &mut self.win.camera_pane.from_above;
            ui.selectable_value(above, false, word(&words::FROM_CAMERA, lang));
            ui.selectable_value(above, true, word(&words::FROM_ABOVE, lang));
        });
        if let Some(e) = &self.win.camera_pane.error {
            ui.label(egui::RichText::new(word(&words::FAILED, lang)).color(DANGER));
            ui.label(egui::RichText::new(e.as_str()).color(DANGER));
        }
        let from_above = self.win.camera_pane.from_above;
        let serial = self.win.camera_pane.serial;
        let work = self.win.bounds();
        let Some(shot) = &self.win.camera_pane.shot else {
            return;
        };
        ui.label(
            egui::RichText::new(
                word(&words::ERROR, lang)
                    .replace("{0}", &format!("{:.2}", shot.calibration.rms_px))
                    .replace("{1}", &format!("{:.2}", shot.calibration.worst_px)),
            )
            .color(DIM)
            .small(),
        );
        ui.label(
            egui::RichText::new(word(&words::KEY, lang))
                .color(DIM)
                .small(),
        );
        let img = if from_above { &shot.above } else { &shot.seen };
        let loaded = self
            .camera_picture
            .as_ref()
            .is_some_and(|(s, a, _)| *s == serial && *a == from_above);
        if !loaded {
            let texture = ui.ctx().load_texture(
                "camera-picture",
                egui::ColorImage::from_gray([img.w, img.h], &img.data),
                egui::TextureOptions::LINEAR,
            );
            self.camera_picture = Some((serial, from_above, texture));
        }
        let Some((_, _, texture)) = &self.camera_picture else {
            return;
        };
        let room = ui.available_size();
        let size = Vec2::new(img.w as f32, img.h as f32);
        let scale = (room.x / size.x).min(room.y / size.y).clamp(0.1, 4.0);
        let (rect, _) = ui.allocate_exact_size(size * scale, egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.image(
            texture.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        let at = |p: &(f64, f64)| rect.min + Vec2::new(p.0 as f32, p.1 as f32) * scale;
        let draw = |min, max, colour| {
            for line in shot.outline(min, max, from_above) {
                painter.add(egui::Shape::line(
                    line.iter().map(at).collect(),
                    Stroke::new(2.0, colour),
                ));
            }
        };
        draw((0.0, 0.0), shot.bed_mm, BED);
        if let Some((min, max)) = work {
            draw(min, max, WORK);
        }
        // the one notice of the panel, in a corner of the picture; broken into lines when the picture is narrower than it
        let font = egui::FontId::proportional(13.0);
        let notice = painter.layout(
            word(&words::NOTICE, lang).to_string(),
            font,
            DANGER,
            (rect.width() - 12.0).max(40.0),
        );
        let corner = rect.right_top() + Vec2::new(-6.0, 6.0);
        let back = Align2::RIGHT_TOP.anchor_size(corner, notice.size());
        painter.rect_filled(back.expand(3.0), 3.0, Color32::from_black_alpha(220));
        painter.galley(back.min, notice, DANGER);
    }
}
