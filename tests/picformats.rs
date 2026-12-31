// =============================================================================
// EH3D-PHOENIX-LASER - tests/picformats.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The pictures in a BMP or a JPEG file: a BMP of every depth that is read, from the bottom or from the top, and one that is refused; a JPEG made by a small encoder written here for the tests
//! (grey, with restart markers, and with three components with the chroma at half the size) that comes back within a couple of levels, and damaged ones (cut at every length, with bytes
//! changed from a fixed seed) that never panic. No file of anybody is used.

use eh3d_phoenix_laser::picfmt::{from_any, from_bmp, from_jpeg, sniff, zigzag, Format};

const LIMIT: usize = 4_000_000;

// ---------------------------------------------------------------------------------------------
// BMP
// ---------------------------------------------------------------------------------------------

fn bmp(
    w: i32,
    h: i32,
    bpp: u16,
    compression: u32,
    palette: &[[u8; 3]],
    rows: &[Vec<u8>],
) -> Vec<u8> {
    let stride = (w as usize * bpp as usize).div_ceil(32) * 4;
    let data_at = 14 + 40 + palette.len() * 4;
    let mut out = Vec::new();
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((data_at + stride * h.unsigned_abs() as usize) as u32).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(data_at as u32).to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&h.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&bpp.to_le_bytes());
    out.extend_from_slice(&compression.to_le_bytes());
    out.extend_from_slice(&[0; 12]);
    out.extend_from_slice(&(palette.len() as u32).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    for [r, g, b] in palette {
        out.extend_from_slice(&[*b, *g, *r, 0]);
    }
    for row in rows {
        let mut line = row.clone();
        line.resize(stride, 0);
        out.extend_from_slice(&line);
    }
    out
}

#[test]
fn a_bmp_of_24_bits_is_read_from_the_bottom_with_the_padding_of_its_rows() {
    // 3 x 2: the first row stored is the bottom of the picture
    let bottom = vec![0, 0, 0, 255, 255, 255, 0, 0, 255]; // black, white, red (written blue, green, red)
    let top = vec![255, 255, 255, 128, 128, 128, 0, 0, 0];
    let file = bmp(3, 2, 24, 0, &[], &[bottom, top]);
    let g = from_bmp(&file, LIMIT).unwrap();
    assert_eq!((g.w, g.h), (3, 2));
    assert_eq!(g.data, vec![255, 128, 0, 0, 255, 76]);
    assert_eq!(sniff(&file), Format::Bmp);
    assert_eq!(from_any(&file, LIMIT).unwrap(), g);
}

#[test]
fn a_bmp_with_a_palette_is_read_in_8_4_and_1_bits_and_from_the_top() {
    let palette = [[0, 0, 0], [255, 255, 255], [100, 100, 100], [200, 200, 200]];
    // 8 bits, top down (a negative height)
    let g = from_bmp(
        &bmp(2, -2, 8, 0, &palette, &[vec![0, 1], vec![2, 3]]),
        LIMIT,
    )
    .unwrap();
    assert_eq!(g.data, vec![0, 255, 100, 200]);
    // 4 bits: two pixels in a byte, the first in the high half
    let g = from_bmp(&bmp(3, -1, 4, 0, &palette, &[vec![0x01, 0x20]]), LIMIT).unwrap();
    assert_eq!(g.data, vec![0, 255, 100]);
    // 1 bit: the first pixel is the highest bit
    let two = [[0, 0, 0], [255, 255, 255]];
    let g = from_bmp(&bmp(8, -1, 1, 0, &two, &[vec![0b1010_0001]]), LIMIT).unwrap();
    assert_eq!(g.data, vec![255, 0, 255, 0, 0, 0, 0, 255]);
    // an index that the palette does not have is the paper
    let g = from_bmp(&bmp(1, -1, 8, 0, &two, &[vec![9]]), LIMIT).unwrap();
    assert_eq!(g.data, vec![255]);
}

#[test]
fn a_bmp_that_is_compressed_cut_short_too_big_or_without_a_size_is_refused_with_its_code() {
    let ok = bmp(2, 2, 24, 0, &[], &[vec![0; 6], vec![0; 6]]);
    assert!(from_bmp(&ok, LIMIT).is_ok());
    // a picture inside the BMP (compression 4) is not read
    let other = bmp(2, 2, 8, 4, &[[0, 0, 0]], &[vec![0; 2], vec![0; 2]]);
    let e = from_bmp(&other, LIMIT).unwrap_err();
    assert!(e.starts_with("PHOENIX-LASER-LBRN2-BITMAP-FORMAT"), "{e}");
    let e = from_bmp(&ok[..ok.len() - 3], LIMIT).unwrap_err();
    assert!(e.starts_with("PHOENIX-LASER-LBRN2-BITMAP-DATA"), "{e}");
    let e = from_bmp(&ok, 3).unwrap_err();
    assert!(e.starts_with("PHOENIX-LASER-LBRN2-BITMAP-PIXELS"), "{e}");
    // a header that claims a huge picture is refused before anything is allocated
    let mut huge = ok.clone();
    huge[18..22].copy_from_slice(&(100_000i32).to_le_bytes());
    huge[22..26].copy_from_slice(&(100_000i32).to_le_bytes());
    let e = from_bmp(&huge, LIMIT).unwrap_err();
    assert!(e.starts_with("PHOENIX-LASER-LBRN2-BITMAP-PIXELS"), "{e}");
    let mut none = ok.clone();
    none[18..22].copy_from_slice(&0i32.to_le_bytes());
    assert!(from_bmp(&none, LIMIT).is_err());
    assert!(from_bmp(b"BM", LIMIT).is_err());
    assert!(from_bmp(b"", LIMIT).is_err());
}

// ---------------------------------------------------------------------------------------------
// JPEG: a small encoder for the tests (its own tables of codes: 12 categories of 4 bits for the
// differences and 256 symbols of 8 and 9 bits for the rest; no quantization)
// ---------------------------------------------------------------------------------------------

struct Writer {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}

impl Writer {
    fn put(&mut self, value: u32, bits: u32) {
        for i in (0..bits).rev() {
            self.acc = (self.acc << 1) | ((value >> i) & 1);
            self.n += 1;
            if self.n == 8 {
                self.flush_byte();
            }
        }
    }

    fn flush_byte(&mut self) {
        let b = self.acc as u8;
        self.out.push(b);
        if b == 0xFF {
            self.out.push(0);
        }
        self.acc = 0;
        self.n = 0;
    }

    /// Fills the last byte with ones.
    fn align(&mut self) {
        while self.n != 0 {
            self.put(1, 1);
        }
    }
}

fn ac_code(sym: u8) -> (u32, u32) {
    if sym < 128 {
        (u32::from(sym), 8)
    } else {
        (256 + u32::from(sym - 128), 9)
    }
}

fn category(v: i32) -> u32 {
    32 - (v.unsigned_abs()).leading_zeros()
}

fn put_value(w: &mut Writer, v: i32, cat: u32) {
    let bits = if v < 0 { v + (1 << cat) - 1 } else { v };
    w.put(bits as u32, cat);
}

/// Writes a block whose values (before the shift of 128) are given, with the difference of the DC from `pred`.
fn put_block(w: &mut Writer, coef: &[i32; 64], pred: &mut i32, zz: &[usize; 64]) {
    let diff = coef[0] - *pred;
    *pred = coef[0];
    let cat = category(diff);
    w.put(cat, 4);
    put_value(w, diff, cat);
    let mut run = 0u32;
    let last = (1..64).rev().find(|k| coef[zz[*k]] != 0).unwrap_or(0);
    for k in 1..=last {
        let v = coef[zz[k]];
        if v == 0 {
            run += 1;
            continue;
        }
        while run >= 16 {
            let (c, l) = ac_code(0xF0);
            w.put(c, l);
            run -= 16;
        }
        let cat = category(v);
        let (c, l) = ac_code(((run as u8) << 4) | cat as u8);
        w.put(c, l);
        put_value(w, v, cat);
        run = 0;
    }
    if last < 63 {
        let (c, l) = ac_code(0x00);
        w.put(c, l);
    }
}

fn forward(block: &[[f32; 8]; 8]) -> [i32; 64] {
    let mut out = [0i32; 64];
    for v in 0..8 {
        for u in 0..8 {
            let cu = if u == 0 {
                std::f32::consts::FRAC_1_SQRT_2
            } else {
                1.0
            };
            let cv = if v == 0 {
                std::f32::consts::FRAC_1_SQRT_2
            } else {
                1.0
            };
            let mut s = 0f32;
            for (y, row) in block.iter().enumerate() {
                for (x, value) in row.iter().enumerate() {
                    s += (value - 128.0)
                        * (((2 * x + 1) * u) as f32 * std::f32::consts::PI / 16.0).cos()
                        * (((2 * y + 1) * v) as f32 * std::f32::consts::PI / 16.0).cos();
                }
            }
            out[v * 8 + u] = (0.25 * cu * cv * s).round() as i32;
        }
    }
    out
}

fn segment(marker: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![0xFF, marker];
    out.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(body);
    out
}

/// `pixel(x, y)` is the luminance. `chroma` makes three components with the luminance in blocks of 2 x 2 and the two chroma blocks empty. `restart` is the interval of the restart markers.
fn jpeg(
    w: usize,
    h: usize,
    pixel: &dyn Fn(usize, usize) -> u8,
    chroma: bool,
    restart: usize,
) -> Vec<u8> {
    let zz = zigzag();
    let mut file = vec![0xFF, 0xD8];
    let mut dqt = vec![0u8];
    dqt.extend_from_slice(&[1u8; 64]);
    file.extend(segment(0xDB, &dqt));
    let mut sof = vec![8u8];
    sof.extend_from_slice(&(h as u16).to_be_bytes());
    sof.extend_from_slice(&(w as u16).to_be_bytes());
    if chroma {
        sof.extend_from_slice(&[3, 1, 0x22, 0, 2, 0x11, 0, 3, 0x11, 0]);
    } else {
        sof.extend_from_slice(&[1, 1, 0x11, 0]);
    }
    file.extend(segment(0xC0, &sof));
    let mut dc = vec![0x00u8];
    let mut counts = [0u8; 16];
    counts[3] = 12;
    dc.extend_from_slice(&counts);
    dc.extend(0u8..12);
    file.extend(segment(0xC4, &dc));
    let mut ac = vec![0x10u8];
    let mut counts = [0u8; 16];
    counts[7] = 128;
    counts[8] = 128;
    ac.extend_from_slice(&counts);
    ac.extend((0u16..256).map(|s| s as u8));
    file.extend(segment(0xC4, &ac));
    if restart > 0 {
        file.extend(segment(0xDD, &(restart as u16).to_be_bytes()));
    }
    let mut sos = vec![if chroma { 3 } else { 1 }, 1, 0x00];
    if chroma {
        sos.extend_from_slice(&[2, 0x00, 3, 0x00]);
    }
    sos.extend_from_slice(&[0, 63, 0]);
    file.extend(segment(0xDA, &sos));
    let (bw, bh) = if chroma { (16, 16) } else { (8, 8) };
    let (mcus_x, mcus_y) = (w.div_ceil(bw), h.div_ceil(bh));
    let mut wr = Writer {
        out: Vec::new(),
        acc: 0,
        n: 0,
    };
    let mut preds = [0i32; 3];
    let mut count = 0usize;
    let mut marker = 0u8;
    for my in 0..mcus_y {
        for mx in 0..mcus_x {
            if restart > 0 && count > 0 && count.is_multiple_of(restart) {
                wr.align();
                wr.out.extend_from_slice(&[0xFF, 0xD0 + marker % 8]);
                marker += 1;
                preds = [0; 3];
            }
            count += 1;
            let blocks = if chroma { 2 } else { 1 };
            for by in 0..blocks {
                for bx in 0..blocks {
                    let mut block = [[0f32; 8]; 8];
                    for (y, row) in block.iter_mut().enumerate() {
                        for (x, v) in row.iter_mut().enumerate() {
                            let px = (mx * bw + bx * 8 + x).min(w - 1);
                            let py = (my * bh + by * 8 + y).min(h - 1);
                            *v = f32::from(pixel(px, py));
                        }
                    }
                    put_block(&mut wr, &forward(&block), &mut preds[0], &zz);
                }
            }
            if chroma {
                // two empty chroma blocks: a difference of 0 and the end of the block
                for p in &mut preds[1..3] {
                    put_block(&mut wr, &[0; 64], p, &zz);
                }
            }
        }
    }
    wr.align();
    file.extend(wr.out);
    file.extend_from_slice(&[0xFF, 0xD9]);
    file
}

fn pattern(x: usize, y: usize) -> u8 {
    (((x * 5 + y * 9) % 200) + 20) as u8
}

fn close(a: &eh3d_image::Gray, w: usize, h: usize, f: &dyn Fn(usize, usize) -> u8, tolerance: i32) {
    assert_eq!((a.w, a.h), (w, h));
    for y in 0..h {
        for x in 0..w {
            let (got, want) = (i32::from(a.at(x, y)), i32::from(f(x, y)));
            assert!(
                (got - want).abs() <= tolerance,
                "({x}, {y}): {got} against {want}"
            );
        }
    }
}

#[test]
fn a_grey_jpeg_that_is_not_a_multiple_of_a_block_comes_back_within_two_levels() {
    let file = jpeg(21, 13, &pattern, false, 0);
    assert_eq!(sniff(&file), Format::Jpeg);
    let g = from_jpeg(&file, LIMIT).unwrap();
    close(&g, 21, 13, &pattern, 2);
    assert_eq!(from_any(&file, LIMIT).unwrap(), g);
}

#[test]
fn a_jpeg_with_restart_markers_comes_back_the_same() {
    let plain = from_jpeg(&jpeg(40, 24, &pattern, false, 0), LIMIT).unwrap();
    let marked = from_jpeg(&jpeg(40, 24, &pattern, false, 3), LIMIT).unwrap();
    assert_eq!(plain, marked);
    close(&marked, 40, 24, &pattern, 2);
    // a restart marker that is not where it is due is an error and not a wrong picture
    let mut file = jpeg(40, 24, &pattern, false, 3);
    let at = file.windows(2).position(|p| p == [0xFF, 0xD0]).unwrap();
    file[at + 1] = 0x01;
    assert!(from_jpeg(&file, LIMIT).is_err());
}

#[test]
fn a_jpeg_of_three_components_with_the_chroma_at_half_the_size_gives_its_luminance() {
    let file = jpeg(30, 20, &pattern, true, 0);
    let g = from_jpeg(&file, LIMIT).unwrap();
    close(&g, 30, 20, &pattern, 2);
}

#[test]
fn a_jpeg_that_is_arithmetic_too_big_or_without_its_tables_is_refused_with_its_code() {
    let file = jpeg(16, 16, &pattern, false, 0);
    let mut progressive = file.clone();
    let at = progressive
        .windows(2)
        .position(|p| p == [0xFF, 0xC0])
        .unwrap();
    progressive[at + 1] = 0xC9;
    let e = from_jpeg(&progressive, LIMIT).unwrap_err();
    assert!(e.starts_with("PHOENIX-LASER-LBRN2-BITMAP-FORMAT"), "{e}");
    let e = from_jpeg(&file, 100).unwrap_err();
    assert!(e.starts_with("PHOENIX-LASER-LBRN2-BITMAP-PIXELS"), "{e}");
    // without the quantization table
    let mut none = file.clone();
    let at = none.windows(2).position(|p| p == [0xFF, 0xDB]).unwrap();
    none[at + 1] = 0xFE;
    let e = from_jpeg(&none, LIMIT).unwrap_err();
    assert!(e.starts_with("PHOENIX-LASER-LBRN2-BITMAP-DATA"), "{e}");
    assert!(from_jpeg(&[0xFF, 0xD8], LIMIT).is_err());
    assert!(from_jpeg(&[], LIMIT).is_err());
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

fn project_with(data: &str, extra: &str) -> String {
    format!(
        "<LightBurnProject AppVersion=\"9\" FormatVersion=\"1\"><CutSetting type=\"Image\"><index Value=\"0\"/><name Value=\"P\"/></CutSetting><Shape Type=\"Bitmap\" CutIndex=\"0\" W=\"30\" H=\"20\"{extra} Data=\"{data}\"><XForm>1 0 0 1 0 0</XForm></Shape></LightBurnProject>"
    )
}

#[test]
fn a_bmp_and_a_jpeg_inside_a_project_are_kept_for_engraving_and_a_gamma_is_read() {
    use eh3d_phoenix_laser::lbrn2::read_project;
    use eh3d_phoenix_laser::vector::ReadOptions;
    // a BMP of 3 x 2, from the bottom
    let file = bmp(
        3,
        2,
        24,
        0,
        &[],
        &[
            vec![0, 0, 0, 255, 255, 255, 128, 128, 128],
            vec![255, 255, 255, 0, 0, 0, 64, 64, 64],
        ],
    );
    let p = read_project(
        project_with(&base64(&file), "").as_bytes(),
        &ReadOptions::default(),
    )
    .unwrap();
    assert_eq!(p.pictures.len(), 1);
    let g = &p.pictures[0].gray;
    assert_eq!((g.w, g.h), (3, 2));
    assert_eq!(g.data, vec![255, 0, 64, 0, 255, 128]);
    assert!(p.pictures[0].tone.is_identity());
    // a JPEG of 24 x 16, from the encoder of this test
    let file = jpeg(24, 16, &pattern, false, 0);
    let p = read_project(
        project_with(&base64(&file), "").as_bytes(),
        &ReadOptions::default(),
    )
    .unwrap();
    assert_eq!(p.pictures.len(), 1, "{:?}", p.drawing.warnings);
    close(&p.pictures[0].gray, 24, 16, &pattern, 2);
    // the gamma, the contrast and the brightness of the picture are kept as the tone curve takes them
    let toned = project_with(
        &base64(&file),
        " Gamma=\"2\" Contrast=\"10\" Brightness=\"-5\"",
    );
    let p = read_project(toned.as_bytes(), &ReadOptions::default()).unwrap();
    let t = p.pictures[0].tone;
    assert_eq!((t.gamma, t.contrast, t.brightness), (2.0, 10.0, -5.0));
    assert!(p
        .drawing
        .warnings
        .iter()
        .any(|w| w.contains("scale of the contrast")));
    // a value that the curve refuses is not used, and is said
    let wild = project_with(&base64(&file), " Gamma=\"0\" Contrast=\"900\"");
    let p = read_project(wild.as_bytes(), &ReadOptions::default()).unwrap();
    assert!(p.pictures[0].tone.is_identity());
    assert!(p
        .drawing
        .warnings
        .iter()
        .any(|w| w.contains("was not used")));
    // a limit on the pixels holds from the header of a BMP and of a JPEG
    let mut small = ReadOptions::default();
    small.limits.max_bitmap_pixels = 50;
    let p = read_project(project_with(&base64(&file), "").as_bytes(), &small).unwrap();
    assert!(p.pictures.is_empty());
    assert!(p
        .drawing
        .warnings
        .iter()
        .any(|w| w.contains("PHOENIX-LASER-LBRN2-BITMAP-PIXELS")));
}

#[test]
fn a_jpeg_cut_short_is_an_error_and_not_a_made_up_picture() {
    let file = jpeg(24, 16, &pattern, true, 0);
    assert!(from_jpeg(&file, LIMIT).is_ok());
    for cut in [file.len() / 2, file.len() * 3 / 4] {
        assert!(from_jpeg(&file[..cut], LIMIT).is_err(), "cut at {cut}");
    }
}

#[test]
fn a_damaged_jpeg_is_an_error_or_a_picture_and_never_a_panic() {
    let file = jpeg(24, 16, &pattern, true, 2);
    for cut in 0..file.len() {
        let _ = from_jpeg(&file[..cut], LIMIT);
    }
    // bytes changed from a fixed seed
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..400 {
        let mut damaged = file.clone();
        for _ in 0..1 + next() % 4 {
            let at = (next() % damaged.len() as u64) as usize;
            damaged[at] = (next() & 0xFF) as u8;
        }
        let _ = from_jpeg(&damaged, 1_000_000);
    }
    let bmp_file = bmp(5, 4, 24, 0, &[], &vec![vec![7; 15]; 4]);
    for cut in 0..bmp_file.len() {
        let _ = from_bmp(&bmp_file[..cut], LIMIT);
    }
    for _ in 0..400 {
        let mut damaged = bmp_file.clone();
        let at = (next() % damaged.len() as u64) as usize;
        damaged[at] = (next() & 0xFF) as u8;
        let _ = from_bmp(&damaged, 1_000_000);
    }
}

/// The codes of a GIF without compression gain: a clear code before every two pixels keeps the codes three bits wide.
fn gif_codes(pixels: &[u8]) -> Vec<u8> {
    let (mut out, mut acc, mut bits) = (Vec::new(), 0u32, 0u32);
    let mut put = |code: u32, out: &mut Vec<u8>| {
        acc |= code << bits;
        bits += 3;
        while bits >= 8 {
            out.push((acc & 255) as u8);
            acc >>= 8;
            bits -= 8;
        }
    };
    for pair in pixels.chunks(2) {
        put(4, &mut out);
        for &p in pair {
            put(u32::from(p), &mut out);
        }
    }
    put(5, &mut out);
    put(0, &mut out);
    put(0, &mut out);
    out
}

/// A GIF of four greys (0, 85, 170, 255).
fn gif(w: u8, h: u8, interlaced: bool, transparent: Option<u8>, codes: &[u8]) -> Vec<u8> {
    let mut f = b"GIF89a".to_vec();
    f.extend([w, 0, h, 0, 0x81, 0, 0]);
    for v in [0u8, 85, 170, 255] {
        f.extend([v, v, v]);
    }
    if let Some(t) = transparent {
        f.extend([0x21, 0xF9, 4, 1, 0, 0, t, 0]);
    }
    f.extend([
        0x2C,
        0,
        0,
        0,
        0,
        w,
        0,
        h,
        0,
        if interlaced { 0x40 } else { 0 },
        2,
    ]);
    f.push(codes.len() as u8);
    f.extend_from_slice(codes);
    f.extend([0, 0x3B]);
    f
}

#[test]
fn a_gif_is_read_interlaced_or_not_and_its_transparent_pixels_are_paper() {
    let file = gif(2, 2, false, None, &gif_codes(&[0, 1, 2, 3]));
    assert_eq!(sniff(&file), Format::Gif);
    let g = from_any(&file, LIMIT).unwrap();
    assert_eq!((g.w, g.h), (2, 2));
    assert_eq!(g.data, [0, 85, 170, 255]);
    let clear = gif(2, 2, false, Some(0), &gif_codes(&[0, 1, 0, 3]));
    assert_eq!(from_any(&clear, LIMIT).unwrap().data, [255, 85, 255, 255]);
    // the rows of an interlaced picture of one column are stored as 0, 4, 2, 1, 3
    let tall = gif(1, 5, true, None, &gif_codes(&[0, 1, 2, 3, 1]));
    assert_eq!(from_any(&tall, LIMIT).unwrap().data, [0, 255, 170, 85, 85]);
}

#[test]
fn a_gif_that_repeats_codes_is_unpacked() {
    // clear, 0, then the code this very step defines (6 = "00"), then 6 again: 0 00 00
    let mut acc = 0u32;
    for (k, code) in [4u32, 0, 6, 6].into_iter().enumerate() {
        acc |= code << (3 * k);
    }
    let file = gif(5, 1, false, None, &acc.to_le_bytes()[..2]);
    assert_eq!(from_any(&file, LIMIT).unwrap().data, [0; 5]);
}

#[test]
fn a_gif_that_is_cut_short_too_big_or_wrong_is_refused_and_never_stops_the_program() {
    let file = gif(2, 2, false, None, &gif_codes(&[0, 1, 2, 3]));
    assert!(from_any(&file, 3)
        .unwrap_err()
        .starts_with("PHOENIX-LASER-LBRN2-BITMAP-PIXELS"));
    for cut in 0..file.len() - 2 {
        assert!(from_any(&file[..cut], LIMIT).is_err(), "{cut}");
    }
    for at in 0..file.len() {
        for value in [0u8, 1, 7, 8, 12, 0x21, 0x2C, 0x7F, 0xFF] {
            let mut damaged = file.clone();
            damaged[at] = value;
            let _ = from_any(&damaged, 1_000_000);
        }
    }
    let undefined = gif(2, 2, false, None, &[0x3C, 0x00]);
    assert!(from_any(&undefined, LIMIT).is_err());
}

/// A run-length coded BMP: the header of `bmp` followed by the codes as they are.
fn coded(w: i32, h: i32, bpp: u16, compression: u32, palette: &[[u8; 3]], codes: &[u8]) -> Vec<u8> {
    let mut file = bmp(w, h, bpp, compression, palette, &[]);
    file.extend_from_slice(codes);
    file
}

#[test]
fn a_run_length_coded_bmp_is_read_and_what_it_passes_over_is_paper() {
    let grey: Vec<[u8; 3]> = [0u8, 85, 170, 255].iter().map(|&v| [v, v, v]).collect();
    // 4 x 2 at 8 bits: the bottom row is one pixel and three literal ones, the top row one pixel and the rest passed over
    let codes = [1, 1, 0, 3, 2, 3, 0, 0, 0, 0, 1, 2, 0, 1];
    let g = from_bmp(&coded(4, 2, 8, 1, &grey, &codes), LIMIT).unwrap();
    assert_eq!(g.data, [170, 255, 255, 255, 85, 170, 255, 0]);
    // a jump leaves paper behind it
    let g = from_bmp(&coded(4, 1, 8, 1, &grey, &[0, 2, 2, 0, 2, 0, 0, 1]), LIMIT).unwrap();
    assert_eq!(g.data, [255, 255, 0, 0]);
    // 4 bits: a run alternates the two halves of its byte
    let g = from_bmp(&coded(4, 1, 4, 2, &grey, &[4, 0x12, 0, 1]), LIMIT).unwrap();
    assert_eq!(g.data, [85, 170, 85, 170]);
    let file = coded(3, 1, 4, 2, &grey, &[0, 3, 0x01, 0x20, 0, 1]);
    assert_eq!(from_bmp(&file, LIMIT).unwrap().data, [0, 85, 170]);
    for cut in 0..file.len() - 1 {
        assert!(from_bmp(&file[..cut], LIMIT).is_err(), "{cut}");
    }
    // runs and jumps far past the picture are cut, not an error of memory
    let mut far = Vec::new();
    for _ in 0..1000 {
        far.extend([0, 2, 255, 255, 255, 1, 0, 0]);
    }
    far.extend([0, 1]);
    assert_eq!(
        from_bmp(&coded(2, 2, 8, 1, &grey, &far), LIMIT)
            .unwrap()
            .data,
        [255; 4]
    );
    // from the top is not something a run-length coded BMP does
    assert!(from_bmp(&coded(4, -1, 8, 1, &grey, &[0, 1]), LIMIT).is_err());
}

/// Three components with the chroma at half size, one scan for each; the luminance first or last.
fn scans_apart(
    w: usize,
    h: usize,
    pixel: &dyn Fn(usize, usize) -> u8,
    luma_first: bool,
) -> Vec<u8> {
    let interleaved = jpeg(w, h, pixel, true, 0);
    let at = interleaved
        .windows(2)
        .position(|p| p == [0xFF, 0xDA])
        .unwrap();
    let mut file = interleaved[..at].to_vec();
    let zz = zigzag();
    let scan = |id: u8, blocks: &[[i32; 64]]| {
        let mut out = segment(0xDA, &[1, id, 0x00, 0, 63, 0]);
        let mut wr = Writer {
            out: Vec::new(),
            acc: 0,
            n: 0,
        };
        let mut pred = 0;
        for b in blocks {
            put_block(&mut wr, b, &mut pred, &zz);
        }
        wr.align();
        out.extend(wr.out);
        out
    };
    let mut luma = Vec::new();
    for by in 0..h.div_ceil(8) {
        for bx in 0..w.div_ceil(8) {
            let mut block = [[0f32; 8]; 8];
            for (y, row) in block.iter_mut().enumerate() {
                for (x, v) in row.iter_mut().enumerate() {
                    *v = f32::from(pixel((bx * 8 + x).min(w - 1), (by * 8 + y).min(h - 1)));
                }
            }
            luma.push(forward(&block));
        }
    }
    let chroma = vec![[0; 64]; w.div_ceil(2).div_ceil(8) * h.div_ceil(2).div_ceil(8)];
    let parts = [scan(1, &luma), scan(2, &chroma), scan(3, &chroma)];
    let order: [usize; 3] = if luma_first { [0, 1, 2] } else { [1, 2, 0] };
    for k in order {
        file.extend(&parts[k]);
    }
    file.extend_from_slice(&[0xFF, 0xD9]);
    file
}

#[test]
fn a_sequential_jpeg_with_one_scan_for_each_component_gives_its_luminance() {
    for luma_first in [true, false] {
        let file = scans_apart(30, 20, &pattern, luma_first);
        let g = from_jpeg(&file, LIMIT).unwrap();
        close(&g, 30, 20, &pattern, 2);
        for len in 0..file.len() {
            let _ = from_jpeg(&file[..len], LIMIT);
        }
    }
}
