// =============================================================================
// EH3D-PHOENIX-LASER - src/picfmt.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - pictures in a BMP or a JPEG file.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! The shared reader of pictures (`eh3d-image`) reads a PGM and a PNG. A picture inside a project, or given to `engrave`, can also be a BMP or a JPEG, so this module reads those two into
//! grey levels, written from the public description of the formats and nothing else. A BMP is read when it is not compressed (1, 4, 8, 24 or 32 bits); a JPEG is read when it is of the
//! sequential kind (baseline or extended, 8 bits, grey or three components, one scan) and only its luminance is kept. Progressive and arithmetic JPEGs, the BMP that is run-length
//! coded, a picture of several scans and a CMYK picture are refused with `PHOENIX-LASER-LBRN2-BITMAP-FORMAT`; a damaged picture is `-DATA` and one with more pixels than the limit is `-PIXELS`,
//! and the size is read from the header before anything is allocated. Nothing here ever reads outside of the bytes it is given.

use crate::lbrn2_pic::{CODE_DATA, CODE_FORMAT, CODE_PIXELS};
use eh3d_image::Gray;

/// The picture formats this program tells apart by their first bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Png,
    Pgm,
    Bmp,
    Jpeg,
    Other,
}

/// What the first bytes say a picture is.
pub fn sniff(bytes: &[u8]) -> Format {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Format::Png
    } else if bytes.starts_with(b"P2") || bytes.starts_with(b"P5") {
        Format::Pgm
    } else if bytes.starts_with(b"BM") {
        Format::Bmp
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Format::Jpeg
    } else {
        Format::Other
    }
}

/// The picture with a share of each edge cut away, each a percent of the width (left and right) or of the height (top and bottom) from 0 to 90, the two of an axis together at most 90, so
/// that something is always left. The share is rounded to whole pixels and a share that rounds to no pixel leaves the edge as it is.
pub fn crop_percent(
    g: &Gray,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
) -> Result<Gray, String> {
    for (name, v) in [
        ("left", left),
        ("top", top),
        ("right", right),
        ("bottom", bottom),
    ] {
        if !(v.is_finite() && (0.0..=90.0).contains(&v)) {
            return Err(format!("the {name} crop is {v} %: it is from 0 to 90"));
        }
    }
    if left + right > 90.0 || top + bottom > 90.0 {
        return Err("the crop of the two sides of an axis is at most 90 % together".to_string());
    }
    let cut = |share: f64, n: usize| ((share / 100.0) * n as f64).round() as usize;
    let (x0, x1) = (cut(left, g.w), g.w.saturating_sub(cut(right, g.w)));
    let (y0, y1) = (cut(top, g.h), g.h.saturating_sub(cut(bottom, g.h)));
    if x1 <= x0 || y1 <= y0 {
        return Err("the crop leaves no pixel of the picture".to_string());
    }
    let mut data = Vec::with_capacity((x1 - x0) * (y1 - y0));
    for y in y0..y1 {
        for x in x0..x1 {
            data.push(g.at(x, y));
        }
    }
    Gray::new(x1 - x0, y1 - y0, data)
}

/// A picture of any format that is read, as grey levels, within `max_pixels`.
pub fn from_any(bytes: &[u8], max_pixels: usize) -> Result<Gray, String> {
    match sniff(bytes) {
        Format::Bmp => from_bmp(bytes, max_pixels),
        Format::Jpeg => from_jpeg(bytes, max_pixels),
        _ => eh3d_image::from_bytes(bytes),
    }
}

fn claim(w: usize, h: usize, max_pixels: usize) -> Result<(), String> {
    let px = w.saturating_mul(h);
    if w == 0 || h == 0 || px > max_pixels {
        Err(format!(
            "{CODE_PIXELS}: the picture has {w} x {h} pixels and the limit is {max_pixels} (max_bitmap_pixels)"
        ))
    } else {
        Ok(())
    }
}

fn damaged(why: &str) -> String {
    format!("{CODE_DATA}: {why}")
}

fn refused(why: &str) -> String {
    format!("{CODE_FORMAT}: {why}")
}

fn le16(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_le_bytes([
        *b.get(at)?,
        *b.get(at + 1)?,
    ])))
}

fn le32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes([
        *b.get(at)?,
        *b.get(at + 1)?,
        *b.get(at + 2)?,
        *b.get(at + 3)?,
    ]))
}

fn luma(r: u8, g: u8, b: u8) -> u8 {
    ((u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114 + 500) / 1000) as u8
}

/// Reads a BMP that is not compressed: 1, 4, 8, 24 or 32 bits, from the bottom or from the top. The alpha of a 32-bit picture is ignored.
pub fn from_bmp(bytes: &[u8], max_pixels: usize) -> Result<Gray, String> {
    if !bytes.starts_with(b"BM") {
        return Err(damaged("the BMP has no signature"));
    }
    let short = || damaged("the BMP is cut short");
    let data_at = le32(bytes, 10).ok_or_else(short)? as usize;
    let dib = le32(bytes, 14).ok_or_else(short)? as usize;
    if dib < 40 {
        return Err(refused(
            "the BMP has the old header of 12 bytes, which is not read",
        ));
    }
    let w = le32(bytes, 18).ok_or_else(short)? as i32;
    let h = le32(bytes, 22).ok_or_else(short)? as i32;
    let bpp = le16(bytes, 28).ok_or_else(short)? as usize;
    let compression = le32(bytes, 30).ok_or_else(short)?;
    if w <= 0 || h == 0 || h == i32::MIN {
        return Err(damaged("the BMP has no size"));
    }
    if compression != 0 && !(compression == 3 && bpp == 32) {
        return Err(refused(
            "the BMP is compressed (run-length coded or with its own masks), which is not read",
        ));
    }
    if ![1, 4, 8, 24, 32].contains(&bpp) {
        return Err(refused(&format!("the BMP has {bpp} bits for each pixel")));
    }
    let (w, top_down, hh) = (w as usize, h < 0, h.unsigned_abs() as usize);
    claim(w, hh, max_pixels)?;
    let stride = (w
        .checked_mul(bpp)
        .and_then(|b| b.checked_add(31))
        .ok_or_else(short)?
        / 32)
        * 4;
    let need = stride
        .checked_mul(hh)
        .and_then(|n| n.checked_add(data_at))
        .ok_or_else(short)?;
    if bytes.len() < need {
        return Err(short());
    }
    let mut palette: Vec<u8> = Vec::new();
    if bpp <= 8 {
        let used = le32(bytes, 46).ok_or_else(short)? as usize;
        let n = if used == 0 {
            1usize << bpp
        } else {
            used.min(1 << bpp)
        };
        for i in 0..n {
            let at = 14 + dib + i * 4;
            let (b, g, r) = (
                *bytes.get(at).ok_or_else(short)?,
                *bytes.get(at + 1).ok_or_else(short)?,
                *bytes.get(at + 2).ok_or_else(short)?,
            );
            palette.push(luma(r, g, b));
        }
    }
    let mut data = Vec::with_capacity(w * hh);
    for row in 0..hh {
        let y = if top_down { row } else { hh - 1 - row };
        let line = &bytes[data_at + y * stride..data_at + (y + 1) * stride];
        for x in 0..w {
            let v = match bpp {
                1 => palette_at(&palette, (line[x / 8] >> (7 - x % 8)) & 1),
                4 => palette_at(
                    &palette,
                    (line[x / 2] >> (if x % 2 == 0 { 4 } else { 0 })) & 15,
                ),
                8 => palette_at(&palette, line[x]),
                24 => luma(line[x * 3 + 2], line[x * 3 + 1], line[x * 3]),
                _ => luma(line[x * 4 + 2], line[x * 4 + 1], line[x * 4]),
            };
            data.push(v);
        }
    }
    Gray::new(w, hh, data)
}

/// A color that the palette does not have is white (the paper), so that a damaged picture burns nothing.
fn palette_at(palette: &[u8], i: u8) -> u8 {
    palette.get(usize::from(i)).copied().unwrap_or(255)
}

// ---------------------------------------------------------------------------------------------
// JPEG
// ---------------------------------------------------------------------------------------------

/// The order in which the 64 values of a block are stored (from the low frequencies to the high ones), made by walking the diagonals of the block.
pub fn zigzag() -> [usize; 64] {
    let mut z = [0usize; 64];
    let (mut x, mut y, mut up) = (0i32, 0i32, true);
    for slot in &mut z {
        *slot = (y * 8 + x) as usize;
        if up {
            if x == 7 {
                y += 1;
                up = false;
            } else if y == 0 {
                x += 1;
                up = false;
            } else {
                x += 1;
                y -= 1;
            }
        } else if y == 7 {
            x += 1;
            up = true;
        } else if x == 0 {
            y += 1;
            up = true;
        } else {
            x -= 1;
            y += 1;
        }
    }
    z
}

/// A table of Huffman codes, kept as the largest code of each length and where its symbols start.
#[derive(Clone, Default)]
struct Huffman {
    max_code: [i32; 18],
    first_code: [i32; 17],
    first_index: [usize; 17],
    symbols: Vec<u8>,
}

impl Huffman {
    fn new(counts: &[u8; 16], symbols: Vec<u8>) -> Result<Huffman, String> {
        let total: usize = counts.iter().map(|c| usize::from(*c)).sum();
        if total != symbols.len() || total == 0 || total > 256 {
            return Err(damaged("a table of Huffman codes is not what it says"));
        }
        let mut h = Huffman {
            max_code: [-1; 18],
            symbols,
            ..Huffman::default()
        };
        let (mut code, mut index) = (0i32, 0usize);
        for len in 1..=16usize {
            let n = i32::from(counts[len - 1]);
            h.first_code[len] = code;
            h.first_index[len] = index;
            if n > 0 {
                code += n;
                index += n as usize;
                if code > (1 << len) {
                    return Err(damaged("a table of Huffman codes has too many codes"));
                }
                h.max_code[len] = code - 1;
            }
            code <<= 1;
        }
        Ok(h)
    }
}

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    acc: u32,
    have: u32,
    /// A marker was met: the bits that follow are zeros.
    hit_marker: bool,
}

impl<'a> Bits<'a> {
    fn bit(&mut self) -> u32 {
        if self.have == 0 {
            let byte = if self.hit_marker || self.at >= self.data.len() {
                self.hit_marker = true;
                0
            } else {
                let b = self.data[self.at];
                if b == 0xFF {
                    match self.data.get(self.at + 1) {
                        Some(0) => {
                            self.at += 2;
                            0xFF
                        }
                        _ => {
                            self.hit_marker = true;
                            0
                        }
                    }
                } else {
                    self.at += 1;
                    b
                }
            };
            self.acc = u32::from(byte);
            self.have = 8;
        }
        self.have -= 1;
        (self.acc >> self.have) & 1
    }

    fn receive(&mut self, n: u32) -> i32 {
        let mut v = 0i32;
        for _ in 0..n {
            v = (v << 1) | self.bit() as i32;
        }
        v
    }

    fn decode(&mut self, h: &Huffman) -> Result<u8, String> {
        let mut code = 0i32;
        for len in 1..=16usize {
            code = (code << 1) | self.bit() as i32;
            if h.max_code[len] >= 0 && code <= h.max_code[len] && code >= h.first_code[len] {
                let i = h.first_index[len] + (code - h.first_code[len]) as usize;
                return h
                    .symbols
                    .get(i)
                    .copied()
                    .ok_or_else(|| damaged("a code of the JPEG names no symbol"));
            }
        }
        Err(damaged("the JPEG has a code that is not in its tables"))
    }

    /// Goes to the next byte and past a restart marker, when the next bytes are one.
    fn restart(&mut self) -> Result<(), String> {
        self.have = 0;
        self.acc = 0;
        self.hit_marker = false;
        match (self.data.get(self.at), self.data.get(self.at + 1)) {
            (Some(0xFF), Some(m)) if (0xD0..=0xD7).contains(m) => {
                self.at += 2;
                Ok(())
            }
            _ => Err(damaged("the JPEG lacks a restart marker where one is due")),
        }
    }
}

/// The value of `n` bits read as a signed number in the way the format writes them.
fn extend(v: i32, n: u32) -> i32 {
    if n == 0 {
        0
    } else if v < (1 << (n - 1)) {
        v - (1 << n) + 1
    } else {
        v
    }
}

struct Component {
    id: u8,
    h: usize,
    v: usize,
    tq: usize,
    dc: usize,
    ac: usize,
}

/// The cosines of the inverse transform of a block: `c[x][u]` is the weight of the frequency `u` at the place `x`.
fn cosines() -> [[f32; 8]; 8] {
    let mut c = [[0f32; 8]; 8];
    for (x, row) in c.iter_mut().enumerate() {
        for (u, v) in row.iter_mut().enumerate() {
            let scale = if u == 0 {
                std::f32::consts::FRAC_1_SQRT_2
            } else {
                1.0
            };
            *v = 0.5
                * scale
                * (((2 * x + 1) as f32) * (u as f32) * std::f32::consts::PI / 16.0).cos();
        }
    }
    c
}

fn idct(coef: &[i32; 64], c: &[[f32; 8]; 8], out: &mut [u8; 64]) {
    let mut tmp = [0f32; 64];
    // along the rows
    for v in 0..8 {
        for x in 0..8 {
            let mut s = 0f32;
            for u in 0..8 {
                s += c[x][u] * coef[v * 8 + u] as f32;
            }
            tmp[v * 8 + x] = s;
        }
    }
    // along the columns
    for x in 0..8 {
        for y in 0..8 {
            let mut s = 0f32;
            for v in 0..8 {
                s += c[y][v] * tmp[v * 8 + x];
            }
            out[y * 8 + x] = (s + 128.5).floor().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Reads a JPEG of the sequential kind into the grey levels of its luminance.
pub fn from_jpeg(bytes: &[u8], max_pixels: usize) -> Result<Gray, String> {
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return Err(damaged("the JPEG has no start marker"));
    }
    let zz = zigzag();
    let mut quant: [Option<[i32; 64]>; 4] = [None; 4];
    let mut dc_tables: [Option<Huffman>; 4] = [None, None, None, None];
    let mut ac_tables: [Option<Huffman>; 4] = [None, None, None, None];
    let mut frame: Option<(usize, usize, Vec<Component>)> = None;
    let mut restart = 0usize;
    let mut at = 2usize;
    loop {
        // the next marker
        while bytes.get(at) == Some(&0xFF) && bytes.get(at + 1) == Some(&0xFF) {
            at += 1;
        }
        let (Some(0xFF), Some(&marker)) = (bytes.get(at), bytes.get(at + 1)) else {
            return Err(damaged("the JPEG ends without a scan"));
        };
        at += 2;
        if marker == 0xD9 {
            return Err(damaged("the JPEG ends without a scan"));
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        let len = usize::from(u16::from_be_bytes([
            *bytes
                .get(at)
                .ok_or_else(|| damaged("the JPEG is cut short"))?,
            *bytes
                .get(at + 1)
                .ok_or_else(|| damaged("the JPEG is cut short"))?,
        ]));
        if len < 2 || at + len > bytes.len() {
            return Err(damaged("a segment of the JPEG is cut short"));
        }
        let seg = &bytes[at + 2..at + len];
        at += len;
        match marker {
            0xDB => {
                let mut p = 0;
                while p < seg.len() {
                    let (precision, id) = (usize::from(seg[p] >> 4), usize::from(seg[p] & 15));
                    p += 1;
                    if id > 3 || precision > 1 {
                        return Err(damaged("a table of quantization is not what it says"));
                    }
                    let mut t = [0i32; 64];
                    for slot in &mut t {
                        *slot =
                            if precision == 0 {
                                i32::from(*seg.get(p).ok_or_else(|| {
                                    damaged("a table of quantization is cut short")
                                })?)
                            } else {
                                let hi = *seg.get(p).ok_or_else(|| {
                                    damaged("a table of quantization is cut short")
                                })?;
                                let lo = *seg.get(p + 1).ok_or_else(|| {
                                    damaged("a table of quantization is cut short")
                                })?;
                                p += 1;
                                i32::from(u16::from_be_bytes([hi, lo]))
                            };
                        p += 1;
                    }
                    quant[id] = Some(t);
                }
            }
            0xC4 => {
                let mut p = 0;
                while p < seg.len() {
                    let (class, id) = (seg[p] >> 4, usize::from(seg[p] & 15));
                    if class > 1 || id > 3 || p + 17 > seg.len() {
                        return Err(damaged("a table of Huffman codes is not what it says"));
                    }
                    let mut counts = [0u8; 16];
                    counts.copy_from_slice(&seg[p + 1..p + 17]);
                    let total: usize = counts.iter().map(|c| usize::from(*c)).sum();
                    if p + 17 + total > seg.len() {
                        return Err(damaged("a table of Huffman codes is cut short"));
                    }
                    let table = Huffman::new(&counts, seg[p + 17..p + 17 + total].to_vec())?;
                    if class == 0 {
                        dc_tables[id] = Some(table);
                    } else {
                        ac_tables[id] = Some(table);
                    }
                    p += 17 + total;
                }
            }
            0xDD => {
                if seg.len() < 2 {
                    return Err(damaged("the restart interval is cut short"));
                }
                restart = usize::from(u16::from_be_bytes([seg[0], seg[1]]));
            }
            0xC0 | 0xC1 => {
                if frame.is_some() {
                    return Err(refused("the JPEG has more than one frame"));
                }
                if seg.len() < 6 || seg[0] != 8 {
                    return Err(refused("the JPEG is not of 8 bits"));
                }
                let h = usize::from(u16::from_be_bytes([seg[1], seg[2]]));
                let w = usize::from(u16::from_be_bytes([seg[3], seg[4]]));
                let n = usize::from(seg[5]);
                if !(n == 1 || n == 3) {
                    return Err(refused("the JPEG is neither grey nor of three components"));
                }
                if seg.len() < 6 + 3 * n {
                    return Err(damaged("the frame of the JPEG is cut short"));
                }
                claim(w, h, max_pixels)?;
                let mut comps = Vec::new();
                for i in 0..n {
                    let s = &seg[6 + 3 * i..9 + 3 * i];
                    let (hs, vs) = (usize::from(s[1] >> 4), usize::from(s[1] & 15));
                    if !(1..=4).contains(&hs) || !(1..=4).contains(&vs) || s[2] > 3 {
                        return Err(damaged("a component of the JPEG is not what it says"));
                    }
                    comps.push(Component {
                        id: s[0],
                        h: if n == 1 { 1 } else { hs },
                        v: if n == 1 { 1 } else { vs },
                        tq: usize::from(s[2]),
                        dc: 0,
                        ac: 0,
                    });
                }
                frame = Some((w, h, comps));
            }
            0xC2 | 0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => {
                return Err(refused(
                    "the JPEG is progressive, lossless or arithmetic, which is not read",
                ));
            }
            0xDA => {
                let Some((w, h, mut comps)) = frame.take() else {
                    return Err(damaged("the JPEG has a scan before its frame"));
                };
                let n = usize::from(
                    *seg.first()
                        .ok_or_else(|| damaged("the scan is cut short"))?,
                );
                if n != comps.len() {
                    return Err(refused("the JPEG has its components in several scans"));
                }
                if seg.len() < 1 + 2 * n + 3 {
                    return Err(damaged("the scan is cut short"));
                }
                for i in 0..n {
                    let (sel, tables) = (seg[1 + 2 * i], seg[2 + 2 * i]);
                    let comp = comps
                        .iter_mut()
                        .find(|c| c.id == sel)
                        .ok_or_else(|| damaged("the scan names a component that is not there"))?;
                    comp.dc = usize::from(tables >> 4);
                    comp.ac = usize::from(tables & 15);
                    if comp.dc > 3 || comp.ac > 3 {
                        return Err(damaged("the scan names a table that is not there"));
                    }
                }
                return decode_scan(
                    &bytes[at..],
                    w,
                    h,
                    &comps,
                    &quant,
                    &dc_tables,
                    &ac_tables,
                    restart,
                    &zz,
                );
            }
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn decode_scan(
    data: &[u8],
    w: usize,
    h: usize,
    comps: &[Component],
    quant: &[Option<[i32; 64]>; 4],
    dc_tables: &[Option<Huffman>; 4],
    ac_tables: &[Option<Huffman>; 4],
    restart: usize,
    zz: &[usize; 64],
) -> Result<Gray, String> {
    let hmax = comps.iter().map(|c| c.h).max().unwrap_or(1);
    let vmax = comps.iter().map(|c| c.v).max().unwrap_or(1);
    let (mcu_w, mcu_h) = (8 * hmax, 8 * vmax);
    let (mcus_x, mcus_y) = (w.div_ceil(mcu_w), h.div_ceil(mcu_h));
    let luma = &comps[0];
    // the luminance plane, as wide and as high as the blocks that cover it
    let (plane_w, plane_h) = (mcus_x * luma.h * 8, mcus_y * luma.v * 8);
    let mut plane = vec![0u8; plane_w * plane_h];
    let cos = cosines();
    let mut bits = Bits {
        data,
        at: 0,
        acc: 0,
        have: 0,
        hit_marker: false,
    };
    let mut pred = vec![0i32; comps.len()];
    let mut counted = 0usize;
    for my in 0..mcus_y {
        for mx in 0..mcus_x {
            if restart > 0 && counted > 0 && counted.is_multiple_of(restart) {
                bits.restart()?;
                pred.iter_mut().for_each(|p| *p = 0);
            }
            counted += 1;
            for (ci, comp) in comps.iter().enumerate() {
                let q = quant[comp.tq].as_ref().ok_or_else(|| {
                    damaged("the JPEG uses a table of quantization it does not have")
                })?;
                let dc = dc_tables[comp.dc].as_ref().ok_or_else(|| {
                    damaged("the JPEG uses a table of Huffman codes it does not have")
                })?;
                let ac = ac_tables[comp.ac].as_ref().ok_or_else(|| {
                    damaged("the JPEG uses a table of Huffman codes it does not have")
                })?;
                for by in 0..comp.v {
                    for bx in 0..comp.h {
                        let mut coef = [0i32; 64];
                        let s = u32::from(bits.decode(dc)?);
                        if s > 15 {
                            return Err(damaged("a difference of the JPEG is too long"));
                        }
                        let diff = extend(bits.receive(s), s);
                        pred[ci] = pred[ci].wrapping_add(diff);
                        coef[0] = pred[ci].wrapping_mul(q[0]);
                        let mut k = 1usize;
                        while k < 64 {
                            let rs = bits.decode(ac)?;
                            let (r, s) = (usize::from(rs >> 4), u32::from(rs & 15));
                            if s == 0 {
                                if r == 15 {
                                    k += 16;
                                    continue;
                                }
                                break;
                            }
                            k += r;
                            if k > 63 {
                                return Err(damaged("a block of the JPEG has too many values"));
                            }
                            coef[zz[k]] = extend(bits.receive(s), s).wrapping_mul(q[k]);
                            k += 1;
                        }
                        if ci == 0 {
                            let mut out = [0u8; 64];
                            idct(&coef, &cos, &mut out);
                            let (px, py) = ((mx * luma.h + bx) * 8, (my * luma.v + by) * 8);
                            for y in 0..8 {
                                let row = (py + y) * plane_w + px;
                                plane[row..row + 8].copy_from_slice(&out[y * 8..y * 8 + 8]);
                            }
                        }
                    }
                }
            }
        }
    }
    // the luminance may be stored at a lower resolution than the biggest component: every pixel takes the block that covers it
    let mut grey = Vec::with_capacity(w * h);
    for y in 0..h {
        let sy = (y * luma.v / vmax).min(plane_h - 1);
        for x in 0..w {
            let sx = (x * luma.h / hmax).min(plane_w - 1);
            grey.push(plane[sy * plane_w + sx]);
        }
    }
    Gray::new(w, h, grey)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_of_a_block_is_made_by_walking_its_diagonals() {
        let z = zigzag();
        assert_eq!(z[..10], [0, 1, 8, 16, 9, 2, 3, 10, 17, 24]);
        assert_eq!(z[63], 63);
        let mut seen = [false; 64];
        for p in z {
            assert!(!seen[p]);
            seen[p] = true;
        }
    }

    #[test]
    fn a_value_of_a_few_bits_is_signed_as_the_format_writes_it() {
        assert_eq!((extend(0, 0), extend(0, 1), extend(1, 1)), (0, -1, 1));
        assert_eq!((extend(0, 3), extend(3, 3), extend(4, 3)), (-7, -4, 4));
    }

    #[test]
    fn the_first_bytes_tell_the_format() {
        assert_eq!(sniff(b"BM...."), Format::Bmp);
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0]), Format::Jpeg);
        assert_eq!(sniff(b"P5\n"), Format::Pgm);
        assert_eq!(sniff(b"GIF89a"), Format::Other);
    }
}
