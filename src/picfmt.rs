// =============================================================================
// EH3D-PHOENIX-LASER - src/picfmt.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - pictures in a BMP, a GIF or a JPEG file.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! The shared reader of pictures (`eh3d-image`) reads a PGM and a PNG. A picture inside a project, or given to `engrave`, can also be a BMP, a GIF or a JPEG, so this module reads those into
//! grey levels, written from the public description of the formats and nothing else. A BMP is read when it is not compressed (1, 4, 8, 24 or 32 bits) or run-length coded (4 or 8 bits); of a GIF only the first picture is read; a JPEG; a JPEG is read when it is of the
//! sequential kind (baseline or extended, 8 bits, grey or three components, in one scan or in one scan for each component) or of the progressive kind (spectral selection and successive approximation, at most 256 scans) and only
//! its luminance is kept. Arithmetic and lossless JPEGs, a BMP with its own masks, a sequential picture with scans of two of its three components and a CMYK JPEG are refused with `PHOENIX-LASER-LBRN2-BITMAP-FORMAT`; a damaged picture is `-DATA` and one with more pixels than the limit is `-PIXELS`,
//! and the size is read from the header before anything is allocated. Nothing here ever reads outside of the bytes it is given.

use crate::lbrn2_pic::{CODE_DATA, CODE_FORMAT, CODE_PIXELS};
use eh3d_image::Gray;

/// The picture formats this program tells apart by their first bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Png,
    Pgm,
    Bmp,
    Gif,
    Jpeg,
    /// PBM, PPM or PAM.
    Pnm,
    Tiff,
    /// No signature of its own: told by its header.
    Tga,
    Qoi,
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
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Format::Gif
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Format::Jpeg
    } else if matches!(bytes, [b'P', b'1' | b'3' | b'4' | b'6' | b'7', s, ..] if s.is_ascii_whitespace())
    {
        Format::Pnm
    } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        Format::Tiff
    } else if bytes.starts_with(b"qoif") {
        Format::Qoi
    } else if crate::picmore::looks_like_tga(bytes) {
        Format::Tga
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
        Format::Gif => from_gif(bytes, max_pixels),
        Format::Jpeg => from_jpeg(bytes, max_pixels),
        Format::Pnm => crate::picmore::from_pnm(bytes, max_pixels),
        Format::Tiff => crate::picmore::from_tiff(bytes, max_pixels),
        Format::Tga => crate::picmore::from_tga(bytes, max_pixels),
        Format::Qoi => crate::picmore::from_qoi(bytes, max_pixels),
        _ => eh3d_image::from_bytes(bytes),
    }
}

pub(crate) fn claim(w: usize, h: usize, max_pixels: usize) -> Result<(), String> {
    let px = w.saturating_mul(h);
    if w == 0 || h == 0 || px > max_pixels {
        Err(format!(
            "{CODE_PIXELS}: the picture has {w} x {h} pixels and the limit is {max_pixels} (max_bitmap_pixels)"
        ))
    } else {
        Ok(())
    }
}

pub(crate) fn damaged(why: &str) -> String {
    format!("{CODE_DATA}: {why}")
}

pub(crate) fn refused(why: &str) -> String {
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

pub(crate) fn luma(r: u8, g: u8, b: u8) -> u8 {
    ((u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114 + 500) / 1000) as u8
}

/// Reads a BMP: 1, 4, 8, 24 or 32 bits that are not compressed, from the bottom or from the top, or 4 and 8 bits that are run-length coded (from the bottom). The alpha of a 32-bit
/// picture is seen over white paper when it is not the same everywhere (most programs leave it at zero).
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
    let rle = (compression == 1 && bpp == 8) || (compression == 2 && bpp == 4);
    if compression != 0 && !rle && !(compression == 3 && bpp == 32) {
        return Err(refused(
            "the BMP is compressed in a way that is not read (its own masks, or a picture inside it)",
        ));
    }
    if rle && h < 0 {
        return Err(damaged("a run-length coded BMP is stored from the bottom"));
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
    if !rle && bytes.len() < need {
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
    if rle {
        let pixels = bytes.get(data_at..).ok_or_else(short)?;
        return Gray::new(w, hh, rle_pixels(pixels, w, hh, bpp, &palette)?);
    }
    let alpha_of = |x: usize, y: usize| bytes[data_at + y * stride + x * 4 + 3];
    let see_through =
        bpp == 32 && (0..hh).any(|y| (0..w).any(|x| alpha_of(x, y) != alpha_of(0, 0)));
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
                _ => {
                    let v = luma(line[x * 4 + 2], line[x * 4 + 1], line[x * 4]);
                    if see_through {
                        let a = u32::from(line[x * 4 + 3]);
                        ((u32::from(v) * a + 255 * (255 - a) + 127) / 255) as u8
                    } else {
                        v
                    }
                }
            };
            data.push(v);
        }
    }
    Gray::new(w, hh, data)
}

/// The pixels of a run-length coded BMP (`BI_RLE8` or `BI_RLE4`), the first row at the top of the result. A pixel that the codes pass over is white, so that it burns nothing; a run that
/// goes past the end of its row is cut there. Every code takes at least two bytes, so the file bounds the work.
fn rle_pixels(
    codes: &[u8],
    w: usize,
    h: usize,
    bpp: usize,
    palette: &[u8],
) -> Result<Vec<u8>, String> {
    let short = || damaged("the BMP is cut short");
    let mut out = vec![255u8; w * h];
    let (mut at, mut x, mut y) = (0usize, 0usize, 0usize);
    let mut put = |x: usize, y: usize, index: u8| {
        if x < w && y < h {
            out[(h - 1 - y) * w + x] = palette_at(palette, index);
        }
    };
    // which of the two halves of a byte the pixel `i` of a run is
    let index = |byte: u8, i: usize| match bpp {
        8 => byte,
        _ if i.is_multiple_of(2) => byte >> 4,
        _ => byte & 15,
    };
    loop {
        let count = usize::from(*codes.get(at).ok_or_else(short)?);
        let value = *codes.get(at + 1).ok_or_else(short)?;
        at += 2;
        if count > 0 {
            for i in 0..count {
                put(x.saturating_add(i), y, index(value, i));
            }
            x = x.saturating_add(count);
            continue;
        }
        match value {
            0 => {
                x = 0;
                y = y.saturating_add(1);
            }
            1 => return Ok(out),
            2 => {
                x = x.saturating_add(usize::from(*codes.get(at).ok_or_else(short)?));
                y = y.saturating_add(usize::from(*codes.get(at + 1).ok_or_else(short)?));
                at += 2;
            }
            n => {
                let n = usize::from(n);
                let length = if bpp == 8 { n } else { n.div_ceil(2) };
                let block = codes.get(at..at + length).ok_or_else(short)?;
                for i in 0..n {
                    let byte = block[if bpp == 8 { i } else { i / 2 }];
                    put(x.saturating_add(i), y, index(byte, i));
                }
                x = x.saturating_add(n);
                // a block of literal pixels is padded to an even length
                at += length + length % 2;
            }
        }
    }
}

/// Reads the first picture of a GIF (87a or 89a, interlaced or not) on a white screen of the size the file gives. A transparent pixel is white; the other pictures of an animation are not
/// read.
pub fn from_gif(bytes: &[u8], max_pixels: usize) -> Result<Gray, String> {
    if sniff(bytes) != Format::Gif {
        return Err(damaged("the GIF has no signature"));
    }
    let short = || damaged("the GIF is cut short");
    let w = le16(bytes, 6).ok_or_else(short)? as usize;
    let h = le16(bytes, 8).ok_or_else(short)? as usize;
    claim(w, h, max_pixels)?;
    let flags = *bytes.get(10).ok_or_else(short)?;
    let mut at = 13usize;
    let table = |at: &mut usize, flags: u8| -> Result<Vec<u8>, String> {
        if flags & 0x80 == 0 {
            return Ok(Vec::new());
        }
        let n = 2usize << (flags & 7);
        let colors = bytes.get(*at..*at + n * 3).ok_or_else(short)?;
        *at += n * 3;
        Ok(colors
            .as_chunks::<3>()
            .0
            .iter()
            .map(|&[r, g, b]| luma(r, g, b))
            .collect())
    };
    let global = table(&mut at, flags)?;
    let mut transparent: Option<u8> = None;
    loop {
        match *bytes.get(at).ok_or_else(short)? {
            // an extension: only the one that names the transparent color of the next picture matters
            0x21 => {
                let label = *bytes.get(at + 1).ok_or_else(short)?;
                at += 2;
                if label == 0xF9 && bytes.get(at) == Some(&4) {
                    let control = bytes.get(at + 1..at + 5).ok_or_else(short)?;
                    transparent = (control[0] & 1 != 0).then_some(control[3]);
                }
                sub_blocks(bytes, &mut at, None)?;
            }
            0x2C => break,
            0x3B => return Err(damaged("the GIF has no picture")),
            _ => return Err(damaged("the GIF has a block that the format does not have")),
        }
    }
    let left = le16(bytes, at + 1).ok_or_else(short)? as usize;
    let top = le16(bytes, at + 3).ok_or_else(short)? as usize;
    let iw = le16(bytes, at + 5).ok_or_else(short)? as usize;
    let ih = le16(bytes, at + 7).ok_or_else(short)? as usize;
    let local_flags = *bytes.get(at + 9).ok_or_else(short)?;
    at += 10;
    claim(iw, ih, max_pixels)?;
    let local = table(&mut at, local_flags)?;
    let palette = if local.is_empty() { &global } else { &local };
    if palette.is_empty() {
        return Err(damaged("the GIF has no colors"));
    }
    let min_code = u32::from(*bytes.get(at).ok_or_else(short)?);
    at += 1;
    let mut packed = Vec::new();
    sub_blocks(bytes, &mut at, Some(&mut packed))?;
    let indices = lzw(&packed, min_code, iw * ih)?;
    let rows: Vec<usize> = if local_flags & 0x40 == 0 {
        (0..ih).collect()
    } else {
        // the four passes of an interlaced picture
        [(0, 8), (4, 8), (2, 4), (1, 2)]
            .into_iter()
            .flat_map(|(from, step)| (from..ih).step_by(step))
            .collect()
    };
    let mut out = vec![255u8; w * h];
    for (line, &row) in indices.chunks_exact(iw).zip(&rows) {
        for (x, &i) in line.iter().enumerate() {
            let (px, py) = (left + x, top + row);
            if px < w && py < h && transparent != Some(i) {
                out[py * w + px] = palette_at(palette, i);
            }
        }
    }
    Gray::new(w, h, out)
}

/// Walks the blocks of a GIF (a length and that many bytes, ended by a length of zero), keeping their bytes when `into` is given.
fn sub_blocks(bytes: &[u8], at: &mut usize, mut into: Option<&mut Vec<u8>>) -> Result<(), String> {
    let short = || damaged("the GIF is cut short");
    loop {
        let n = usize::from(*bytes.get(*at).ok_or_else(short)?);
        *at += 1;
        if n == 0 {
            return Ok(());
        }
        let block = bytes.get(*at..*at + n).ok_or_else(short)?;
        if let Some(out) = into.as_deref_mut() {
            out.extend_from_slice(block);
        }
        *at += n;
    }
}

/// The LZW of a GIF: exactly `want` indices, from codes of `min_code + 1` to 12 bits, the lowest bit first.
fn lzw(packed: &[u8], min_code: u32, want: usize) -> Result<Vec<u8>, String> {
    const TABLE: usize = 4096;
    if !(2..=8).contains(&min_code) {
        return Err(damaged(
            "the GIF has a code size that the format does not have",
        ));
    }
    let clear = 1usize << min_code;
    let end = clear + 1;
    // each code is the code before it and one more index
    let mut prefix = vec![0u16; TABLE];
    let mut suffix = vec![0u8; TABLE];
    let mut first = vec![0u8; TABLE];
    for i in 0..clear {
        suffix[i] = i as u8;
        first[i] = i as u8;
    }
    let (mut next, mut size) = (end + 1, min_code + 1);
    let mut before: Option<usize> = None;
    let (mut acc, mut bits, mut at) = (0u32, 0u32, 0usize);
    let mut out = Vec::with_capacity(want);
    let mut stack = Vec::with_capacity(TABLE);
    while out.len() < want {
        while bits < size {
            let byte = *packed
                .get(at)
                .ok_or_else(|| damaged("the GIF has less data than pixels"))?;
            acc |= u32::from(byte) << bits;
            bits += 8;
            at += 1;
        }
        let code = (acc & ((1 << size) - 1)) as usize;
        acc >>= size;
        bits -= size;
        if code == clear {
            next = end + 1;
            size = min_code + 1;
            before = None;
            continue;
        }
        if code == end {
            return Err(damaged("the GIF has less data than pixels"));
        }
        // a code may be the one that this very step defines, and nothing past it
        if code > next || (code == next && before.is_none()) {
            return Err(damaged("the GIF has a code that was never defined"));
        }
        if let Some(b) = before {
            if next < TABLE {
                prefix[next] = b as u16;
                suffix[next] = first[if code == next { b } else { code }];
                first[next] = first[b];
                next += 1;
                if next == (1 << size) && size < 12 {
                    size += 1;
                }
            }
        }
        let mut c = code;
        while c >= clear {
            stack.push(suffix[c]);
            c = usize::from(prefix[c]);
        }
        stack.push(c as u8);
        while let Some(i) = stack.pop() {
            if out.len() < want {
                out.push(i);
            }
        }
        before = Some(code);
    }
    Ok(out)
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
    /// A bit was asked for after the last one of the data: the picture that comes of it is made up.
    invented: bool,
}

impl<'a> Bits<'a> {
    fn bit(&mut self) -> u32 {
        if self.have == 0 {
            let byte = if self.hit_marker || self.at >= self.data.len() {
                self.hit_marker = true;
                self.invented = true;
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
                            self.invented = true;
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
    let gray = decode_jpeg(bytes, max_pixels)?;
    upright(gray, exif_orientation(bytes).unwrap_or(1))
}

/// The orientation that the Exif block of a JPEG gives (the tag 0x0112, from 1 to 8), when it has one. A block that cannot be followed gives nothing: the picture is taken as it is stored.
pub fn exif_orientation(bytes: &[u8]) -> Option<usize> {
    let mut at = 2usize;
    loop {
        let head = bytes.get(at..at + 4)?;
        // the blocks before the first scan are the ones that describe the picture
        if head[0] != 0xFF || head[1] == 0xDA {
            return None;
        }
        let len = usize::from(u16::from_be_bytes([head[2], head[3]]));
        let seg = bytes.get(at + 4..at + 2 + len)?;
        if head[1] == 0xE1 && seg.starts_with(b"Exif\0\0") {
            return tiff_orientation(&seg[6..]);
        }
        at += 2 + len;
    }
}

fn tiff_orientation(t: &[u8]) -> Option<usize> {
    let big = match t.get(..2)? {
        b"MM" => true,
        b"II" => false,
        _ => return None,
    };
    let u16_at = |a: usize| {
        let v: [u8; 2] = t.get(a..a.checked_add(2)?)?.try_into().ok()?;
        Some(usize::from(if big {
            u16::from_be_bytes(v)
        } else {
            u16::from_le_bytes(v)
        }))
    };
    let u32_at = |a: usize| {
        let v: [u8; 4] = t.get(a..a.checked_add(4)?)?.try_into().ok()?;
        Some(if big {
            u32::from_be_bytes(v)
        } else {
            u32::from_le_bytes(v)
        } as usize)
    };
    let directory = u32_at(4)?;
    (0..u16_at(directory)?)
        .map(|i| directory.saturating_add(2 + 12 * i))
        .find(|&e| u16_at(e) == Some(0x0112))
        .and_then(|e| u16_at(e + 8))
        .filter(|v| (1..=8).contains(v))
}

/// A picture as it has to be looked at: turned and mirrored as the orientation of Exif and of TIFF says (1 is as it is stored; any other number than 2 to 8 leaves it so).
pub fn upright(g: Gray, orientation: usize) -> Result<Gray, String> {
    if !(2..=8).contains(&orientation) {
        return Ok(g);
    }
    let turned = orientation >= 5;
    let (w, h) = if turned { (g.h, g.w) } else { (g.w, g.h) };
    let mut data = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = match orientation {
                2 => (g.w - 1 - x, y),
                3 => (g.w - 1 - x, g.h - 1 - y),
                4 => (x, g.h - 1 - y),
                5 => (y, x),
                6 => (y, g.h - 1 - x),
                7 => (g.w - 1 - y, g.h - 1 - x),
                _ => (g.w - 1 - y, x),
            };
            data.push(g.at(sx, sy));
        }
    }
    Gray::new(w, h, data)
}

fn decode_jpeg(bytes: &[u8], max_pixels: usize) -> Result<Gray, String> {
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return Err(damaged("the JPEG has no start marker"));
    }
    let zz = zigzag();
    let mut quant: [Option<[i32; 64]>; 4] = [None; 4];
    let mut dc_tables: [Option<Huffman>; 4] = [None, None, None, None];
    let mut ac_tables: [Option<Huffman>; 4] = [None, None, None, None];
    let mut frame: Option<(usize, usize, Vec<Component>)> = None;
    let mut prog: Option<Progressive> = None;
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
            if let Some(st) = prog.as_ref().filter(|s| s.scans > 0) {
                return st.finish(&quant, &zz);
            }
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
            0xC0..=0xC2 => {
                if frame.is_some() || prog.is_some() {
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
                if marker == 0xC2 {
                    prog = Some(Progressive::new(w, h, comps));
                } else {
                    frame = Some((w, h, comps));
                }
            }
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => {
                return Err(refused(
                    "the JPEG is lossless or arithmetic, which is not read",
                ));
            }
            0xDA if prog.is_some() => {
                let st = prog
                    .as_mut()
                    .ok_or_else(|| damaged("the JPEG has no frame"))?;
                let used =
                    progressive_scan(st, seg, &bytes[at..], restart, &dc_tables, &ac_tables, &zz)?;
                // the next marker comes after the entropy-coded bytes
                at += used;
            }
            0xDA => {
                // a picture whose components come one scan each: the ones that are not the luminance are passed over
                if let Some((_, _, comps)) = frame.as_ref() {
                    if seg.first() == Some(&1)
                        && comps.len() > 1
                        && seg.get(1) != Some(&comps[0].id)
                    {
                        if !comps.iter().any(|c| seg.get(1) == Some(&c.id)) {
                            return Err(damaged("the scan names a component that is not there"));
                        }
                        at += entropy_len(&bytes[at..]);
                        continue;
                    }
                }
                let Some((w, h, mut comps)) = frame.take() else {
                    return Err(damaged("the JPEG has a scan before its frame"));
                };
                let n = usize::from(
                    *seg.first()
                        .ok_or_else(|| damaged("the scan is cut short"))?,
                );
                if n != comps.len() && n != 1 {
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
                if n == comps.len() {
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
                // the luminance alone: its blocks are not interleaved, and it may be smaller than the picture
                let hmax = comps.iter().map(|c| c.h).max().unwrap_or(1);
                let vmax = comps.iter().map(|c| c.v).max().unwrap_or(1);
                let l = &comps[0];
                let (lw, lh) = ((w * l.h).div_ceil(hmax), (h * l.v).div_ceil(vmax));
                let alone = [Component {
                    id: l.id,
                    h: 1,
                    v: 1,
                    tq: l.tq,
                    dc: l.dc,
                    ac: l.ac,
                }];
                let small = decode_scan(
                    &bytes[at..],
                    lw,
                    lh,
                    &alone,
                    &quant,
                    &dc_tables,
                    &ac_tables,
                    restart,
                    &zz,
                )?;
                let mut grey = Vec::with_capacity(w * h);
                for y in 0..h {
                    let sy = (y * l.v / vmax).min(lh.saturating_sub(1));
                    for x in 0..w {
                        grey.push(small.at((x * l.h / hmax).min(lw.saturating_sub(1)), sy));
                    }
                }
                return Gray::new(w, h, grey);
            }
            _ => {}
        }
    }
}

/// How many bytes of entropy-coded data there are before the next marker (a stuffed zero and a restart marker are part of the data).
fn entropy_len(data: &[u8]) -> usize {
    data.windows(2)
        .position(|p| p[0] == 0xFF && !matches!(p[1], 0x00 | 0xFF | 0xD0..=0xD7))
        .unwrap_or(data.len())
}

/// The most scans a progressive JPEG may have (a real one has about ten; a bound against a file that repeats a scan for ever).
const MAX_PROGRESSIVE_SCANS: usize = 256;

/// A progressive JPEG while its scans are read: the coefficients of the blocks of the luminance, which every scan adds bits to. The chroma is read (its bits have to be passed) and thrown away.
struct Progressive {
    w: usize,
    h: usize,
    comps: Vec<Component>,
    hmax: usize,
    vmax: usize,
    coefs: Vec<i32>,
    row_blocks: usize,
    col_blocks: usize,
    scans: usize,
}

impl Progressive {
    fn new(w: usize, h: usize, comps: Vec<Component>) -> Progressive {
        let hmax = comps.iter().map(|c| c.h).max().unwrap_or(1);
        let vmax = comps.iter().map(|c| c.v).max().unwrap_or(1);
        let (mcus_x, mcus_y) = (w.div_ceil(8 * hmax), h.div_ceil(8 * vmax));
        let (row_blocks, col_blocks) = (mcus_x * comps[0].h, mcus_y * comps[0].v);
        Progressive {
            w,
            h,
            hmax,
            vmax,
            coefs: vec![0; row_blocks * col_blocks * 64],
            row_blocks,
            col_blocks,
            comps,
            scans: 0,
        }
    }

    /// Turns the coefficients into the grey levels of the picture.
    fn finish(&self, quant: &[Option<[i32; 64]>; 4], zz: &[usize; 64]) -> Result<Gray, String> {
        let luma = &self.comps[0];
        let q = quant[luma.tq]
            .as_ref()
            .ok_or_else(|| damaged("the JPEG uses a table of quantization it does not have"))?;
        let (plane_w, plane_h) = (self.row_blocks * 8, self.col_blocks * 8);
        let mut plane = vec![0u8; plane_w * plane_h];
        let cos = cosines();
        for by in 0..self.col_blocks {
            for bx in 0..self.row_blocks {
                let at = (by * self.row_blocks + bx) * 64;
                let mut coef = [0i32; 64];
                for (k, &place) in zz.iter().enumerate() {
                    coef[place] = self.coefs[at + place].wrapping_mul(q[k]);
                }
                let mut out = [0u8; 64];
                idct(&coef, &cos, &mut out);
                for y in 0..8 {
                    let row = (by * 8 + y) * plane_w + bx * 8;
                    plane[row..row + 8].copy_from_slice(&out[y * 8..y * 8 + 8]);
                }
            }
        }
        let mut grey = Vec::with_capacity(self.w * self.h);
        for y in 0..self.h {
            let sy = (y * luma.v / self.vmax).min(plane_h - 1);
            for x in 0..self.w {
                let sx = (x * luma.h / self.hmax).min(plane_w - 1);
                grey.push(plane[sy * plane_w + sx]);
            }
        }
        Gray::new(self.w, self.h, grey)
    }
}

/// What one scan of a progressive JPEG asks for: the band of the zigzag it carries and the bits of the values it carries (`ah` = 0 for the first time, else a refinement).
#[derive(Clone, Copy)]
struct Band {
    ss: usize,
    se: usize,
    ah: u32,
    al: u32,
}

/// The tables and the state a block of a scan is read with.
struct ScanState<'a> {
    band: Band,
    dc: Option<&'a Huffman>,
    ac: Option<&'a Huffman>,
    zz: &'a [usize; 64],
}

/// Reads one block of a scan of a progressive JPEG into `coef` (the values in their place in the block, not yet multiplied by the quantization table).
fn progressive_block(
    bits: &mut Bits,
    coef: &mut [i32],
    s: &ScanState,
    pred: &mut i32,
    eobrun: &mut u32,
) -> Result<(), String> {
    let Band { ss, se, ah, al } = s.band;
    if ss == 0 {
        if ah == 0 {
            let dc = s.dc.ok_or_else(|| {
                damaged("the JPEG uses a table of Huffman codes it does not have")
            })?;
            let n = u32::from(bits.decode(dc)?);
            if n > 15 {
                return Err(damaged("a difference of the JPEG is too long"));
            }
            *pred = pred.wrapping_add(extend(bits.receive(n), n));
            coef[0] = pred.wrapping_shl(al);
        } else if bits.bit() == 1 {
            coef[0] |= 1 << al;
        }
        return Ok(());
    }
    let ac =
        s.ac.ok_or_else(|| damaged("the JPEG uses a table of Huffman codes it does not have"))?;
    if ah == 0 {
        if *eobrun > 0 {
            *eobrun -= 1;
            return Ok(());
        }
        let mut k = ss;
        while k <= se {
            let rs = bits.decode(ac)?;
            let (r, n) = (usize::from(rs >> 4), u32::from(rs & 15));
            if n == 0 {
                if r < 15 {
                    *eobrun = (1u32 << r) - 1;
                    if r > 0 {
                        *eobrun += bits.receive(r as u32) as u32;
                    }
                    break;
                }
                k += 16;
                continue;
            }
            k += r;
            if k > se {
                return Err(damaged("a block of the JPEG has too many values"));
            }
            coef[s.zz[k]] = extend(bits.receive(n), n).wrapping_shl(al);
            k += 1;
        }
        return Ok(());
    }
    // the refinement of the values of a band: one more bit for the values that are known, and the new values that are +1 or -1 at this bit
    let (p1, m1) = (1i32 << al, -1i32 << al);
    let mut k = ss;
    if *eobrun == 0 {
        while k <= se {
            let rs = bits.decode(ac)?;
            let (mut r, n) = (i32::from(rs >> 4), u32::from(rs & 15));
            let mut value = 0;
            if n != 0 {
                if n != 1 {
                    return Err(damaged(
                        "a value of a refinement of the JPEG is not one bit",
                    ));
                }
                value = if bits.bit() == 1 { p1 } else { m1 };
            } else if r != 15 {
                *eobrun = 1u32 << r;
                if r > 0 {
                    *eobrun += bits.receive(r as u32) as u32;
                }
                break;
            }
            while k <= se {
                let c = &mut coef[s.zz[k]];
                if *c != 0 {
                    if bits.bit() == 1 && (*c & p1) == 0 {
                        *c += if *c >= 0 { p1 } else { m1 };
                    }
                } else {
                    r -= 1;
                    if r < 0 {
                        break;
                    }
                }
                k += 1;
            }
            if value != 0 && k <= se {
                coef[s.zz[k]] = value;
            }
            k += 1;
        }
    }
    if *eobrun > 0 {
        while k <= se {
            let c = &mut coef[s.zz[k]];
            if *c != 0 && bits.bit() == 1 && (*c & p1) == 0 {
                *c += if *c >= 0 { p1 } else { m1 };
            }
            k += 1;
        }
        *eobrun -= 1;
    }
    Ok(())
}

/// Reads one scan of a progressive JPEG (`header` is what follows the length of its marker, `data` what follows the header) into the coefficients, and tells how many bytes of `data` the scan took
/// (up to the next marker).
fn progressive_scan(
    st: &mut Progressive,
    header: &[u8],
    data: &[u8],
    restart: usize,
    dc_tables: &[Option<Huffman>; 4],
    ac_tables: &[Option<Huffman>; 4],
    zz: &[usize; 64],
) -> Result<usize, String> {
    st.scans += 1;
    if st.scans > MAX_PROGRESSIVE_SCANS {
        return Err(refused("the JPEG has too many scans"));
    }
    let n = usize::from(
        *header
            .first()
            .ok_or_else(|| damaged("the scan is cut short"))?,
    );
    if n == 0 || n > st.comps.len() || header.len() < 1 + 2 * n + 3 {
        return Err(damaged("the scan is cut short"));
    }
    // the components of the scan, with their tables
    let mut sel: Vec<(usize, usize, usize)> = Vec::new();
    for i in 0..n {
        let (id, tables) = (header[1 + 2 * i], header[2 + 2 * i]);
        let ci = st
            .comps
            .iter()
            .position(|c| c.id == id)
            .ok_or_else(|| damaged("the scan names a component that is not there"))?;
        if sel.iter().any(|(c, _, _)| *c == ci) {
            return Err(damaged("the scan names a component twice"));
        }
        let (dc, ac) = (usize::from(tables >> 4), usize::from(tables & 15));
        if dc > 3 || ac > 3 {
            return Err(damaged("the scan names a table that is not there"));
        }
        sel.push((ci, dc, ac));
    }
    let p = &header[1 + 2 * n..];
    let band = Band {
        ss: usize::from(p[0]),
        se: usize::from(p[1]),
        ah: u32::from(p[2] >> 4),
        al: u32::from(p[2] & 15),
    };
    if band.ss > band.se
        || band.se > 63
        || band.al > 13
        || (band.ss == 0 && band.se != 0)
        || (band.ss > 0 && n != 1)
        || (band.ah != 0 && band.ah != band.al + 1)
    {
        return Err(damaged(
            "a scan of the JPEG asks for what the format does not have",
        ));
    }
    // where the bytes of the scan end: at the first marker that is not a stuffed zero or a restart
    let mut end = 0usize;
    while end + 1 < data.len() {
        if data[end] == 0xFF
            && data[end + 1] != 0
            && !(0xD0..=0xD7).contains(&data[end + 1])
            && data[end + 1] != 0xFF
        {
            break;
        }
        end += 1;
    }
    if end + 1 >= data.len() {
        end = data.len();
    }
    // only the luminance is kept: a scan of one chroma component has nothing to give
    if n == 1 && sel[0].0 != 0 {
        return Ok(end);
    }
    let mut bits = Bits {
        data: &data[..end],
        at: 0,
        acc: 0,
        have: 0,
        hit_marker: false,
        invented: false,
    };
    let mut pred = vec![0i32; st.comps.len()];
    let mut eobrun = 0u32;
    let mut counted = 0usize;
    let state = |dc: usize, ac: usize| ScanState {
        band,
        dc: dc_tables[dc].as_ref(),
        ac: ac_tables[ac].as_ref(),
        zz,
    };
    if n > 1 {
        // the blocks of every component, MCU by MCU
        let luma = (st.comps[0].h, st.comps[0].v);
        let mcus_x = st.w.div_ceil(8 * st.hmax);
        let mcus_y = st.h.div_ceil(8 * st.vmax);
        for my in 0..mcus_y {
            for mx in 0..mcus_x {
                if restart > 0 && counted > 0 && counted.is_multiple_of(restart) {
                    bits.restart()?;
                    pred.iter_mut().for_each(|v| *v = 0);
                }
                counted += 1;
                for &(ci, dc, ac) in &sel {
                    let (ch, cv) = (st.comps[ci].h, st.comps[ci].v);
                    let s = state(dc, ac);
                    for by in 0..cv {
                        for bx in 0..ch {
                            if ci == 0 {
                                let at =
                                    ((my * luma.1 + by) * st.row_blocks + mx * luma.0 + bx) * 64;
                                progressive_block(
                                    &mut bits,
                                    &mut st.coefs[at..at + 64],
                                    &s,
                                    &mut pred[ci],
                                    &mut eobrun,
                                )?;
                            } else {
                                let mut scratch = [0i32; 64];
                                progressive_block(
                                    &mut bits,
                                    &mut scratch,
                                    &s,
                                    &mut pred[ci],
                                    &mut eobrun,
                                )?;
                            }
                        }
                    }
                }
            }
        }
    } else {
        // one component alone: its own blocks, row by row, as many as its size needs
        let (ci, dc, ac) = sel[0];
        let c = &st.comps[ci];
        let bw = (st.w * c.h).div_ceil(st.hmax).div_ceil(8);
        let bh = (st.h * c.v).div_ceil(st.vmax).div_ceil(8);
        let s = state(dc, ac);
        for by in 0..bh {
            for bx in 0..bw {
                if restart > 0 && counted > 0 && counted.is_multiple_of(restart) {
                    bits.restart()?;
                    pred.iter_mut().for_each(|v| *v = 0);
                    eobrun = 0;
                }
                counted += 1;
                let at = (by * st.row_blocks + bx) * 64;
                progressive_block(
                    &mut bits,
                    &mut st.coefs[at..at + 64],
                    &s,
                    &mut pred[ci],
                    &mut eobrun,
                )?;
            }
        }
    }
    Ok(end)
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
        invented: false,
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
    if bits.invented {
        return Err(damaged("the JPEG ends before its picture does"));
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
        assert_eq!(sniff(b"GIF89a"), Format::Gif);
        assert_eq!(sniff(b"GIF90a"), Format::Other);
    }
}
