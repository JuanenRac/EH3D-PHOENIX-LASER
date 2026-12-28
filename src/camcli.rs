// =============================================================================
// EH3D-PHOENIX-LASER - src/camcli.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The command `camera`: the calibration of a camera over the bed from picture files. It reads no camera and moves no machine.

use crate::cli_args::{finish, flag, num};
use crate::whole;
use eh3d_phoenix_laser::camera::{self, Calibration};
use eh3d_phoenix_laser::lang::Lang;
use eh3d_phoenix_laser::pathlist;
use eh3d_phoenix_laser::register;
use eh3d_phoenix_laser::vconfig::{self, Settings};
use eh3d_phoenix_laser::window::{same_file, write_atomic, write_atomic_bytes};
use std::fs;
use std::path::Path;

const USAGE: &str =
    "camera needs simulate OUT.pgm, calibrate PICTURE OUT.cal or rectify PICTURE CALIBRATION OUT.pgm";

/// What `calibrate` says, in the order of [`Lang::ALL`]: `{0}` the file, `{1}` the error (root of the mean of the squares) and `{2}` the worst dot, pixels.
const CALIBRATED: [&str; 8] = [
    "wrote {0}: reprojection error {1} pixels, worst dot {2} pixels. Checked on this picture only; it says nothing of a camera that moved.",
    "escrito {0}: error de reproyección {1} píxeles, peor punto {2} píxeles. Comprobado solo con esta imagen; no dice nada de una cámara que se haya movido.",
    "{0} geschrieben: Rückprojektionsfehler {1} Pixel, schlechtester Punkt {2} Pixel. Nur an diesem Bild geprüft; über eine verschobene Kamera sagt das nichts.",
    "{0} écrit : erreur de reprojection {1} pixels, pire point {2} pixels. Vérifié sur cette image seulement ; rien n'est dit d'une caméra déplacée.",
    "scritto {0}: errore di riproiezione {1} pixel, punto peggiore {2} pixel. Controllato solo su questa immagine; non dice nulla di una telecamera spostata.",
    "{0} を書き出しました：再投影誤差 {1} ピクセル、最悪の点 {2} ピクセル。この画像でのみ確認しています。カメラが動いた場合については何も保証しません。",
    "已写入 {0}：重投影误差 {1} 像素，最差的点 {2} 像素。仅在这张图片上检查过；相机移动后不作任何保证。",
    "{0} escrito: erro de reprojeção {1} píxeis, pior ponto {2} píxeis. Verificado apenas nesta imagem; nada diz sobre uma câmara que se tenha mexido.",
];

const RECTIFIED: [&str; 8] = [
    "wrote {0}: {1} x {2} pixels seen from straight above; give it to align with --px-per-mm {3}",
    "escrito {0}: {1} x {2} píxeles vistos desde arriba; páselo a align con --px-per-mm {3}",
    "{0} geschrieben: {1} x {2} Pixel senkrecht von oben gesehen; an align mit --px-per-mm {3} übergeben",
    "{0} écrit : {1} x {2} pixels vus d'en haut ; à donner à align avec --px-per-mm {3}",
    "scritto {0}: {1} x {2} pixel visti dall'alto; da passare ad align con --px-per-mm {3}",
    "{0} を書き出しました：真上から見た {1} x {2} ピクセル。align には --px-per-mm {3} で渡してください",
    "已写入 {0}：正上方视角的 {1} x {2} 像素图；请用 --px-per-mm {3} 交给 align",
    "{0} escrito: {1} x {2} píxeis vistos de cima; passe-o a align com --px-per-mm {3}",
];

const SIMULATED: [&str; 8] = [
    "wrote {0}: a simulated picture of the board, {1} x {2} pixels; no camera took it",
    "escrito {0}: una imagen simulada del tablero, {1} x {2} píxeles; ninguna cámara la ha tomado",
    "{0} geschrieben: ein simuliertes Bild der Tafel, {1} x {2} Pixel; keine Kamera hat es aufgenommen",
    "{0} écrit : une image simulée de la mire, {1} x {2} pixels ; aucune caméra ne l'a prise",
    "scritto {0}: un'immagine simulata della scacchiera, {1} x {2} pixel; nessuna telecamera l'ha scattata",
    "{0} を書き出しました：ボードの模擬画像 {1} x {2} ピクセル。カメラで撮影したものではありません",
    "已写入 {0}：标定板的模拟图片 {1} x {2} 像素；并非相机拍摄",
    "{0} escrito: uma imagem simulada do tabuleiro, {1} x {2} píxeis; nenhuma câmara a tirou",
];

fn say(table: &[&str; 8], lang: Lang, values: &[&str]) -> String {
    let at = Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0);
    values
        .iter()
        .enumerate()
        .fold(table[at].to_string(), |text, (i, v)| {
            text.replace(&format!("{{{i}}}"), v)
        })
}

/// An output is never written over a file it is made from.
fn not_over(out: &str, sources: &[Option<&str>]) -> Result<(), String> {
    if sources
        .iter()
        .flatten()
        .any(|s| same_file(Path::new(s), Path::new(out)))
    {
        return Err(format!(
            "{out}: the output would be written over a file it is made from"
        ));
    }
    Ok(())
}

fn picture(path: &str, s: &Settings) -> Result<eh3d_image::Gray, String> {
    let meta = fs::metadata(path).map_err(|e| format!("{path}: {e}"))?;
    if meta.len() > s.read.limits.max_file_bytes as u64 {
        return Err(format!(
            "{path}: the file is larger than {} bytes (max_file_bytes)",
            s.read.limits.max_file_bytes
        ));
    }
    let bytes = pathlist::read_file(path).map_err(|e| format!("{path}: {e}"))?;
    eh3d_phoenix_laser::picfmt::from_any(&bytes, s.read.limits.max_bitmap_pixels)
        .map_err(|e| format!("{path}: {e}"))
}

fn pair(args: &mut Vec<String>, name: &str) -> Result<Option<(f64, f64)>, String> {
    let Some(v) = flag(args, name)? else {
        return Ok(None);
    };
    let (a, b) = v
        .split_once(',')
        .ok_or_else(|| format!("{name} needs two numbers: A,B"))?;
    Ok(Some((num(a, name)?, num(b, name)?)))
}

fn number(args: &mut Vec<String>, name: &str, default: f64) -> Result<f64, String> {
    flag(args, name)?.map_or(Ok(default), |v| num(&v, name))
}

pub fn camera_job(mut args: Vec<String>) -> Result<(), String> {
    if args.is_empty() {
        return Err(USAGE.into());
    }
    let what = args.remove(0);
    let config = flag(&mut args, "--config")?;
    let settings = match &config {
        Some(path) => vconfig::load(Path::new(path))?,
        None => Settings::default(),
    };
    let lang = match flag(&mut args, "--lang")? {
        Some(code) => Lang::from_code(&code).ok_or_else(|| {
            format!("--lang '{code}' is not one of en, es, de, fr, it, ja, zh or pt")
        })?,
        None => Lang::from_env(),
    };
    let board = settings.camera;
    match what.as_str() {
        "simulate" => {
            let size = pair(&mut args, "--size-px")?.unwrap_or((1280.0, 960.0));
            let tilt = number(&mut args, "--tilt", 0.1)?;
            let k1 = number(&mut args, "--k1", -0.08)?;
            let k2 = number(&mut args, "--k2", 0.01)?;
            let dot = number(&mut args, "--dot-mm", board.pitch_mm / 5.0)?;
            finish(&args, 1)?;
            let out = args.first().ok_or(USAGE)?;
            not_over(out, &[config.as_deref()])?;
            if size.0.fract() != 0.0 || size.1.fract() != 0.0 || size.0 < 16.0 || size.1 < 16.0 {
                return Err("--size-px needs W,H in whole pixels, 16 or more".into());
            }
            let cam =
                camera::example_camera(&board, size.0 as usize, size.1 as usize, tilt, k1, k2)?;
            let img = camera::simulate(&cam, &board, dot)?;
            write_atomic_bytes(Path::new(out), &register::to_pgm(&img))?;
            println!(
                "{}",
                say(
                    &SIMULATED,
                    lang,
                    &[out, &img.w.to_string(), &img.h.to_string()]
                )
            );
            Ok(())
        }
        "calibrate" => {
            let threshold = match flag(&mut args, "--threshold")? {
                Some(v) => u8::try_from(whole(&v, "--threshold")?)
                    .map_err(|_| "--threshold is from 0 to 255")?,
                None => 128,
            };
            finish(&args, 2)?;
            let [input, out] = args.as_slice() else {
                return Err(USAGE.into());
            };
            not_over(out, &[config.as_deref(), Some(input)])?;
            let img = picture(input, &settings)?;
            let cal =
                camera::calibrate(&img, &board, threshold).map_err(|e| format!("{input}: {e}"))?;
            write_atomic(Path::new(out), &cal.text())?;
            println!(
                "{}",
                say(
                    &CALIBRATED,
                    lang,
                    &[
                        out,
                        &format!("{:.3}", cal.rms_px),
                        &format!("{:.3}", cal.worst_px)
                    ]
                )
            );
            Ok(())
        }
        "rectify" => {
            let px_per_mm = num(
                &flag(&mut args, "--px-per-mm")?.ok_or("rectify needs --px-per-mm S")?,
                "--px-per-mm",
            )?;
            let bed = pair(&mut args, "--bed")?
                .or(settings.machine.bed_mm)
                .ok_or("rectify needs --bed W,H or the bed of the settings")?;
            finish(&args, 3)?;
            let [input, calibration, out] = args.as_slice() else {
                return Err(USAGE.into());
            };
            not_over(out, &[config.as_deref(), Some(input), Some(calibration)])?;
            let text =
                pathlist::read_text(calibration).map_err(|e| format!("{calibration}: {e}"))?;
            let cal = Calibration::parse(&text).map_err(|e| format!("{calibration}: {e}"))?;
            let img = picture(input, &settings)?;
            let flat = camera::rectify(&img, &cal, bed, px_per_mm)?;
            write_atomic_bytes(Path::new(out), &register::to_pgm(&flat))?;
            println!(
                "{}",
                say(
                    &RECTIFIED,
                    lang,
                    &[
                        out,
                        &flat.w.to_string(),
                        &flat.h.to_string(),
                        &px_per_mm.to_string()
                    ]
                )
            );
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}
