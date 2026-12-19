// =============================================================================
// EH3D-PHOENIX-LASER - tests/picture_options.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The options of a picture in the command `engrave`: a BMP is read like a PNG, a share of each edge can be cut away (`--crop`), and the gamma, the contrast and the brightness of the picture
//! of a project and the dither of its layer are used when neither the command line nor the material says otherwise. Pictures and projects written here; nothing is burnt.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let dir =
            std::env::temp_dir().join(format!("eh3d-laser-picopt-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }

    fn write(&self, name: &str, bytes: &[u8]) -> String {
        fs::write(self.0.join(name), bytes).unwrap();
        self.path(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .env("EH3D_KEYCHAIN", "off")
        .args(args)
        .output()
        .unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).to_string()
}

fn png_of(w: u32, h: u32, levels: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Grayscale);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().unwrap();
        writer.write_image_data(levels).unwrap();
    }
    out
}

fn base64(bytes: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(A[(n >> 18) as usize & 63] as char);
        out.push(A[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            A[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            A[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// A 24-bit BMP of `w` x `h` whose pixels all have the level given (rows padded to four bytes, from the bottom).
fn bmp_of(w: u32, h: u32, level: u8) -> Vec<u8> {
    let stride = ((w * 24).div_ceil(32) * 4) as usize;
    let data_at = 54u32;
    let mut out = Vec::new();
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(data_at + stride as u32 * h).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&data_at.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&[0; 24]);
    for _ in 0..h {
        let mut row = vec![level; (w * 3) as usize];
        row.resize(stride, 0);
        out.extend_from_slice(&row);
    }
    out
}

fn gradient(w: u32, h: u32) -> Vec<u8> {
    (0..w * h)
        .map(|i| ((i % w) * 255 / (w - 1)) as u8)
        .collect()
}

#[test]
fn a_bmp_is_engraved_like_a_png() {
    let s = Scratch::new("bmp");
    let file = s.write("dark.bmp", &bmp_of(6, 4, 40));
    let o = run(&[
        "engrave",
        &file,
        "--dry-run",
        "--width-mm",
        "6",
        "--dot-mm",
        "1",
    ]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(out(&o).contains("6 x 4 dots"), "{}", out(&o));
    // a picture that the program cannot read (a GIF with nothing in it) says so
    let gif = s.write("x.gif", b"GIF89a\x01\x00\x01\x00\x00\x00\x00");
    let o = run(&["engrave", &gif, "--dry-run", "--width-mm", "6"]);
    assert!(!o.status.success());
}

#[test]
fn a_share_of_each_edge_is_cut_away_before_the_picture_is_engraved() {
    let s = Scratch::new("crop");
    let file = s.write("grad.png", &png_of(20, 10, &gradient(20, 10)));
    let whole = run(&[
        "engrave",
        &file,
        "--dry-run",
        "--width-mm",
        "20",
        "--dot-mm",
        "1",
    ]);
    assert!(whole.status.success(), "{}", err(&whole));
    assert!(out(&whole).contains("20 x 10 dots"), "{}", out(&whole));
    // a quarter off each side leaves half of the width and all of the height
    let cut = run(&[
        "engrave",
        &file,
        "--dry-run",
        "--width-mm",
        "10",
        "--dot-mm",
        "1",
        "--crop",
        "25,0,25,0",
    ]);
    assert!(cut.status.success(), "{}", err(&cut));
    assert!(out(&cut).contains("10 x 10 dots"), "{}", out(&cut));
    // a share off the top and the bottom changes the height
    let flat = run(&[
        "engrave",
        &file,
        "--dry-run",
        "--width-mm",
        "20",
        "--dot-mm",
        "1",
        "--crop",
        "0,20,0,30",
    ]);
    assert!(flat.status.success(), "{}", err(&flat));
    assert!(out(&flat).contains("20 x 5 dots"), "{}", out(&flat));
    for bad in [
        "25,0,25",
        "95,0,0,0",
        "50,0,50,0",
        "-1,0,0,0",
        "a,0,0,0",
        "nan,0,0,0",
        "0,0,0,0,0",
    ] {
        let o = run(&[
            "engrave",
            &file,
            "--dry-run",
            "--width-mm",
            "10",
            "--crop",
            bad,
        ]);
        assert!(!o.status.success(), "{bad}");
    }
}

fn project(extra_layer: &str, extra_shape: &str) -> String {
    let data = base64(&png_of(8, 4, &gradient(8, 4)));
    format!(
        "<LightBurnProject AppVersion=\"9\" FormatVersion=\"1\"><CutSetting type=\"Image\"><index Value=\"0\"/><name Value=\"P\"/><maxPower Value=\"20\"/><speed Value=\"30\"/>{extra_layer}</CutSetting><Shape Type=\"Bitmap\" CutIndex=\"0\" W=\"8\" H=\"4\"{extra_shape} Data=\"{data}\"><XForm>1 0 0 1 0 0</XForm></Shape></LightBurnProject>"
    )
}

#[test]
fn the_tone_of_a_picture_and_the_dither_of_its_layer_are_used_unless_the_command_line_says_otherwise(
) {
    let s = Scratch::new("project");
    let file = s.write(
        "p.lbrn2",
        project(
            "<ditherMode Value=\"stucki\"/>",
            " Gamma=\"2\" Contrast=\"10\" Brightness=\"0\"",
        )
        .as_bytes(),
    );
    let base = ["engrave", &file, "--dry-run", "--dot-mm", "1"];
    let o = run(&base);
    assert!(o.status.success(), "{}", err(&o));
    let text = err(&o);
    assert!(
        text.contains(
            "the gamma, the contrast and the brightness of the picture of the project are used"
        ),
        "{text}"
    );
    assert!(
        text.contains("the dither of the layer of the picture (stucki) is used"),
        "{text}"
    );
    // the command line wins: a gamma, a dither
    let mut with_gamma = base.to_vec();
    with_gamma.extend(["--gamma", "1.5"]);
    let o = run(&with_gamma);
    assert!(o.status.success(), "{}", err(&o));
    assert!(
        !err(&o).contains(
            "the gamma, the contrast and the brightness of the picture of the project are used"
        ),
        "{}",
        err(&o)
    );
    let mut with_dither = base.to_vec();
    with_dither.extend(["--dither", "atkinson"]);
    let o = run(&with_dither);
    assert!(o.status.success(), "{}", err(&o));
    assert!(!err(&o).contains("the dither of the layer"), "{}", err(&o));
    // a dither the program does not have is said and the default is used
    let strange = s.write(
        "q.lbrn2",
        project("<ditherMode Value=\"weird\"/>", "").as_bytes(),
    );
    let o = run(&["engrave", &strange, "--dry-run", "--dot-mm", "1"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(
        err(&o).contains("'weird', which this program does not have"),
        "{}",
        err(&o)
    );
    // a picture with nothing of the kind engraves as before
    let plain = s.write("r.lbrn2", project("", "").as_bytes());
    let o = run(&["engrave", &plain, "--dry-run", "--dot-mm", "1"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(
        !err(&o).contains("the dither of the layer")
            && !err(&o).contains("the gamma, the contrast"),
        "{}",
        err(&o)
    );
    // the crop shrinks the size the project gives
    let o = run(&[
        "engrave",
        &plain,
        "--dry-run",
        "--dot-mm",
        "1",
        "--crop",
        "50,0,0,0",
    ]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(out(&o).contains("4 x 4 dots"), "{}", out(&o));
}
