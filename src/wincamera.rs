// =============================================================================
// EH3D-PHOENIX-LASER - src/wincamera.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The part of the state of the window for the panel of the camera over the bed. **The camera is a simulator**: no camera is read. A picture of the board of `[camera]` is drawn with a fixed
//! perspective and lens ([`camera::example_camera`], [`camera::simulate`]), it is calibrated like a picture of a file ([`camera::calibrate`]) and redrawn as seen from straight above
//! ([`camera::rectify`]). Over either of the two the panel draws the edge of the bed and the box of the work. All of it is tested without a screen.

use crate::camera::{self, Board, Calibration};
use crate::lang::Lang;
use crate::window::Window;
use eh3d_image::Gray;

/// The size of the simulated picture, pixels.
pub const SHOT_PX: (usize, usize) = (800, 720);
/// The perspective and the lens of the simulated camera.
const TILT: f64 = 0.08;
const LENS: (f64, f64) = (-0.06, 0.0);
/// The longest side of the picture seen from above, pixels, and the most pixels to the millimetre.
const ABOVE_PX: f64 = 800.0;
const ABOVE_MAX_PER_MM: f64 = 4.0;
/// How many steps each side of an outline is cut into, so that the bend of the lens is seen.
const STEPS: usize = 40;

/// The words of the panel, each in the order of [`Lang::ALL`].
pub mod words {
    pub const NOTICE: [&str; 8] = [
        "SIMULATED - no camera is read",
        "SIMULADO - no se lee ninguna cámara",
        "SIMULIERT - keine Kamera wird gelesen",
        "SIMULÉ - aucune caméra n'est lue",
        "SIMULATO - nessuna telecamera viene letta",
        "模擬 - カメラは読み取っていません",
        "模拟 - 未读取任何相机",
        "SIMULADO - não é lida nenhuma câmara",
    ];
    pub const TAKE: [&str; 8] = [
        "New picture",
        "Nueva imagen",
        "Neues Bild",
        "Nouvelle image",
        "Nuova immagine",
        "新しい画像",
        "新图片",
        "Nova imagem",
    ];
    pub const FROM_CAMERA: [&str; 8] = [
        "As the camera sees it",
        "Como la ve la cámara",
        "Wie die Kamera es sieht",
        "Vue de la caméra",
        "Come la vede la telecamera",
        "カメラから見た画像",
        "相机视角",
        "Como a câmara a vê",
    ];
    pub const FROM_ABOVE: [&str; 8] = [
        "From straight above",
        "Vista desde arriba",
        "Senkrecht von oben",
        "Vue de dessus",
        "Vista dall'alto",
        "真上から見た画像",
        "正上方视角",
        "Vista de cima",
    ];
    pub const ERROR: [&str; 8] = [
        "Reprojection error: {0} px (worst dot {1} px)",
        "Error de reproyección: {0} px (peor punto {1} px)",
        "Reprojektionsfehler: {0} px (schlechtester Punkt {1} px)",
        "Erreur de reprojection : {0} px (pire point {1} px)",
        "Errore di riproiezione: {0} px (punto peggiore {1} px)",
        "再投影誤差: {0} px（最大 {1} px）",
        "重投影误差：{0} 像素（最差点 {1} 像素）",
        "Erro de reprojeção: {0} px (pior ponto {1} px)",
    ];
    pub const KEY: [&str; 8] = [
        "Blue: edge of the bed. Red: box of the work.",
        "Azul: borde de la cama. Rojo: caja del trabajo.",
        "Blau: Rand des Arbeitstischs. Rot: Rahmen der Arbeit.",
        "Bleu : bord du plateau. Rouge : boîte du travail.",
        "Blu: bordo del piano. Rosso: riquadro del lavoro.",
        "青：加工台の端。赤：作業の範囲。",
        "蓝色：工作台边缘。红色：作业范围框。",
        "Azul: limite da mesa. Vermelho: caixa do trabalho.",
    ];
    pub const FAILED: [&str; 8] = [
        "The picture could not be calibrated:",
        "No se ha podido calibrar la imagen:",
        "Das Bild konnte nicht kalibriert werden:",
        "L'image n'a pas pu être calibrée :",
        "Impossibile calibrare l'immagine:",
        "画像をキャリブレーションできませんでした:",
        "无法标定图片：",
        "Não foi possível calibrar a imagem:",
    ];

    pub const ALL: [&[&str; 8]; 7] = [
        &NOTICE,
        &TAKE,
        &FROM_CAMERA,
        &FROM_ABOVE,
        &ERROR,
        &KEY,
        &FAILED,
    ];
}

/// One of the words of the panel in a language.
pub fn word(table: &[&'static str; 8], lang: Lang) -> &'static str {
    table[Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0)]
}

/// A simulated picture with its calibration and the view from above.
#[derive(Debug, Clone)]
pub struct CameraShot {
    pub seen: Gray,
    pub above: Gray,
    pub calibration: Calibration,
    pub bed_mm: (f64, f64),
    pub px_per_mm: f64,
    board: Board,
}

/// What the window keeps for the panel of the camera.
#[derive(Debug, Clone, Default)]
pub struct CameraPane {
    pub shot: Option<CameraShot>,
    /// The view from straight above is shown instead of the picture of the camera.
    pub from_above: bool,
    /// Why the last picture was refused.
    pub error: Option<String>,
    /// Raised at every new picture, so that the drawing knows when to load it again.
    pub serial: u64,
}

/// The bed of the settings, or the board and the same room around it when the settings give none.
fn bed_of(bed: Option<(f64, f64)>, board: &Board) -> (f64, f64) {
    let side = |first: f64, dots: u32| {
        (2.0 * first.max(0.0) + f64::from(dots - 1) * board.pitch_mm).max(board.pitch_mm)
    };
    bed.unwrap_or((
        side(board.first_mm.0, board.columns),
        side(board.first_mm.1, board.rows),
    ))
}

fn shoot(board: Board, bed_mm: (f64, f64)) -> Result<CameraShot, String> {
    let truth = camera::example_camera(&board, SHOT_PX.0, SHOT_PX.1, TILT, LENS.0, LENS.1)?;
    let seen = camera::simulate(&truth, &board, (board.pitch_mm * 0.2).max(1.0))?;
    let calibration = camera::calibrate(&seen, &board, 128)?;
    let px_per_mm = (ABOVE_PX / bed_mm.0.max(bed_mm.1)).min(ABOVE_MAX_PER_MM);
    let above = camera::rectify(&seen, &calibration, bed_mm, px_per_mm)?;
    Ok(CameraShot {
        seen,
        above,
        calibration,
        bed_mm,
        px_per_mm,
        board,
    })
}

impl CameraShot {
    /// The sides of a rectangle of the machine (mm) as lines in the pixels of the view shown. A part that the view does not hold is left out, so a side may come in pieces.
    pub fn outline(
        &self,
        min: (f64, f64),
        max: (f64, f64),
        from_above: bool,
    ) -> Vec<Vec<(f64, f64)>> {
        let corners = [min, (max.0, min.1), max, (min.0, max.1), min];
        let mut lines = Vec::new();
        let mut line: Vec<(f64, f64)> = Vec::new();
        for side in corners.windows(2) {
            let (a, b) = (side[0], side[1]);
            for i in 0..=STEPS {
                let t = i as f64 / STEPS as f64;
                let p = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                match self.pixel(p, from_above) {
                    Some(px) => line.push(px),
                    None => {
                        if line.len() > 1 {
                            lines.push(std::mem::take(&mut line));
                        }
                        line.clear();
                    }
                }
            }
        }
        if line.len() > 1 {
            lines.push(line);
        }
        lines
    }

    fn pixel(&self, p: (f64, f64), from_above: bool) -> Option<(f64, f64)> {
        let (img, px) = if from_above {
            let k = self.px_per_mm;
            (&self.above, (p.0 * k, self.above.h as f64 - p.1 * k))
        } else {
            let px = self.calibration.pixel_of(p);
            // far outside of the board the lens folds the picture over: only a point that comes back from its pixel is drawn
            let back = self.calibration.machine_of(px)?;
            if (back.0 - p.0).hypot(back.1 - p.1) > 1.0 {
                return None;
            }
            (&self.seen, px)
        };
        let inside = |v: f64, hi: usize| v >= 0.0 && v <= hi as f64;
        (inside(px.0, img.w) && inside(px.1, img.h)).then_some(px)
    }
}

impl Window {
    /// Draws a new simulated picture and calibrates it.
    pub fn camera_take(&mut self) -> bool {
        let board = self.settings.camera;
        let bed = bed_of(self.settings.machine.bed_mm, &board);
        self.camera_pane.serial += 1;
        match shoot(board, bed) {
            Ok(shot) => {
                self.camera_pane.shot = Some(shot);
                self.camera_pane.error = None;
                true
            }
            Err(e) => {
                self.camera_pane.shot = None;
                self.camera_pane.error = Some(e);
                false
            }
        }
    }

    /// Takes a picture when there is none, or when the board or the bed of the settings are not the ones of the picture. A refusal is kept until the person asks again.
    pub fn camera_refresh(&mut self) {
        let board = self.settings.camera;
        let bed = bed_of(self.settings.machine.bed_mm, &board);
        let stale = match &self.camera_pane.shot {
            Some(shot) => shot.board != board || shot.bed_mm != bed,
            None => self.camera_pane.error.is_none(),
        };
        if stale {
            self.camera_take();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_simulated_picture_is_calibrated_and_seen_from_above() {
        let mut w = Window::new(Lang::En);
        w.camera_refresh();
        let shot = w.camera_pane.shot.as_ref().expect("a picture");
        assert!(shot.calibration.rms_px < 1.0, "{}", shot.calibration.rms_px);
        assert_eq!((shot.seen.w, shot.seen.h), SHOT_PX);
        assert_eq!(
            shot.above.w as f64,
            (shot.bed_mm.0 * shot.px_per_mm).round()
        );
        // asked again with the same settings, the picture stays
        let serial = w.camera_pane.serial;
        w.camera_refresh();
        assert_eq!(w.camera_pane.serial, serial);
        // another bed, another picture
        w.settings.machine.bed_mm = Some((400.0, 300.0));
        w.camera_refresh();
        assert_eq!(w.camera_pane.serial, serial + 1);
        assert_eq!(w.camera_pane.shot.as_ref().unwrap().bed_mm, (400.0, 300.0));
    }

    #[test]
    fn the_outline_lies_on_the_view_shown() {
        let mut w = Window::new(Lang::En);
        assert!(w.camera_take());
        let shot = w.camera_pane.shot.clone().unwrap();
        let (min, max) = ((20.0, 20.0), (220.0, 170.0));
        for above in [false, true] {
            let lines = shot.outline(min, max, above);
            assert!(!lines.is_empty(), "{above}");
            let img = if above { &shot.above } else { &shot.seen };
            for (x, y) in lines.iter().flatten() {
                assert!(*x >= 0.0 && *x <= img.w as f64 && *y >= 0.0 && *y <= img.h as f64);
            }
        }
        // seen from above a corner is where the pixels to the millimetre put it
        let first = shot.outline(min, max, true)[0][0];
        let k = shot.px_per_mm;
        assert_eq!(first, (20.0 * k, shot.above.h as f64 - 20.0 * k));
        // a box far from the bed is not drawn
        assert!(shot
            .outline((9000.0, 9000.0), (9100.0, 9100.0), false)
            .is_empty());
        assert!(shot
            .outline((9000.0, 9000.0), (9100.0, 9100.0), true)
            .is_empty());
    }

    #[test]
    fn every_word_is_in_the_eight_languages_and_only_the_notice_says_simulated() {
        for table in words::ALL {
            for text in table {
                assert!(!text.trim().is_empty());
            }
        }
        for table in &words::ALL[1..] {
            let en = table[0].to_lowercase();
            assert!(!en.contains("simulat"), "{en}");
        }
    }
}
