// =============================================================================
// EH3D-PHOENIX-LASER - src/picmore.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - pictures in a PBM, a PPM, a PAM, a TGA, a QOI or a TIFF file.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! The other picture formats that are read into grey levels, written from the public description of each format and nothing else: the portable bitmap family (PBM, PPM and PAM; the PGM is
//! the one of the shared reader), TGA (not compressed or run-length coded), QOI and TIFF (the first picture of the file, in strips, not compressed, PackBits or LZW). What is see-through
//! is paper (white). The size is checked against the limit of pixels before anything is allocated, a damaged file is an error with the code of damaged data and nothing is ever read
//! outside of the bytes that are given.

use crate::picfmt::{claim, damaged, luma, refused};
use eh3d_image::Gray;

/// A value seen through `alpha` over white paper.
fn over_paper(v: u8, alpha: u8) -> u8 {
    let a = u32::from(alpha);
    ((u32::from(v) * a + 255 * (255 - a) + 127) / 255) as u8
}

fn short() -> String {
    damaged("the picture is cut short")
}

// ---------------------------------------------------------------- PBM, PPM, PAM

struct Tokens<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Tokens<'a> {
    fn skip(&mut self) {
        while let Some(&c) = self.bytes.get(self.at) {
            if c == b'#' {
                while self.bytes.get(self.at).is_some_and(|&c| c != b'\n') {
                    self.at += 1;
                }
            } else if c.is_ascii_whitespace() {
                self.at += 1;
            } else {
                break;
            }
        }
    }

    fn word(&mut self) -> Result<&'a str, String> {
        self.skip();
        let start = self.at;
        while self
            .bytes
            .get(self.at)
            .is_some_and(|c| !c.is_ascii_whitespace())
        {
            self.at += 1;
        }
        if start == self.at {
            return Err(short());
        }
        std::str::from_utf8(&self.bytes[start..self.at])
            .map_err(|_| damaged("the header is not text"))
    }

    fn number(&mut self) -> Result<usize, String> {
        let w = self.word()?;
        w.parse()
            .map_err(|_| damaged("a number of the picture is not a number"))
    }
}

fn scale(v: usize, max: usize) -> u8 {
    ((v.min(max) * 255 + max / 2) / max) as u8
}

fn max_value(max: usize) -> Result<usize, String> {
    if (1..=65_535).contains(&max) {
        Ok(max)
    } else {
        Err(damaged(
            "the largest value of the picture is from 1 to 65535",
        ))
    }
}

/// Reads a PBM (`P1`, `P4`), a PPM (`P3`, `P6`) or a PAM (`P7`, grey or colour, with or without alpha).
pub fn from_pnm(bytes: &[u8], max_pixels: usize) -> Result<Gray, String> {
    let kind = bytes.get(..2).ok_or_else(short)?.to_vec();
    let mut t = Tokens { bytes, at: 2 };
    match kind.as_slice() {
        b"P1" | b"P4" => {
            let (w, h) = (t.number()?, t.number()?);
            claim(w, h, max_pixels)?;
            let mut data = Vec::with_capacity(w * h);
            if kind.as_slice() == b"P1" {
                // the digits may stand together
                while data.len() < w * h {
                    t.skip();
                    match bytes.get(t.at) {
                        Some(b'0') => data.push(255),
                        Some(b'1') => data.push(0),
                        Some(_) => return Err(damaged("a dot of a PBM is 0 or 1")),
                        None => return Err(short()),
                    }
                    t.at += 1;
                }
            } else {
                let stride = w.div_ceil(8);
                let start = t.at + 1;
                let need = stride
                    .checked_mul(h)
                    .and_then(|n| n.checked_add(start))
                    .ok_or_else(short)?;
                let body = bytes.get(start..need).ok_or_else(short)?;
                for row in body.chunks(stride) {
                    for x in 0..w {
                        let black = row[x / 8] & (0x80 >> (x % 8)) != 0;
                        data.push(if black { 0 } else { 255 });
                    }
                }
            }
            Gray::new(w, h, data)
        }
        b"P3" => {
            let (w, h) = (t.number()?, t.number()?);
            let max = max_value(t.number()?)?;
            claim(w, h, max_pixels)?;
            // a colour takes at least five bytes: a header that claims more than the file can hold is refused before it is allocated
            if bytes.len() / 5 < w * h {
                return Err(short());
            }
            let mut data = Vec::with_capacity(w * h);
            for _ in 0..w * h {
                let (r, g, b) = (t.number()?, t.number()?, t.number()?);
                data.push(luma(scale(r, max), scale(g, max), scale(b, max)));
            }
            Gray::new(w, h, data)
        }
        b"P6" => {
            let (w, h) = (t.number()?, t.number()?);
            let max = max_value(t.number()?)?;
            claim(w, h, max_pixels)?;
            samples(bytes, t.at + 1, w, h, 3, max)
        }
        b"P7" => {
            let (mut w, mut h, mut depth, mut max) = (0usize, 0usize, 0usize, 0usize);
            loop {
                match t.word()? {
                    "WIDTH" => w = t.number()?,
                    "HEIGHT" => h = t.number()?,
                    "DEPTH" => depth = t.number()?,
                    "MAXVAL" => max = t.number()?,
                    "TUPLTYPE" => {
                        t.word()?;
                    }
                    "ENDHDR" => break,
                    _ => return Err(damaged("a line of the PAM header is not known")),
                }
            }
            let max = max_value(max)?;
            if !(1..=4).contains(&depth) {
                return Err(refused("a PAM of more than four values for each dot"));
            }
            claim(w, h, max_pixels)?;
            samples(bytes, t.at + 1, w, h, depth, max)
        }
        _ => Err(refused("this is not a PBM, a PPM or a PAM")),
    }
}

/// The binary samples of a PPM or a PAM: `depth` is 1 (grey), 2 (grey and alpha), 3 (colour) or 4 (colour and alpha).
fn samples(
    bytes: &[u8],
    start: usize,
    w: usize,
    h: usize,
    depth: usize,
    max: usize,
) -> Result<Gray, String> {
    let wide = if max > 255 { 2 } else { 1 };
    let need = w
        .checked_mul(h)
        .and_then(|n| n.checked_mul(depth * wide))
        .and_then(|n| n.checked_add(start))
        .ok_or_else(short)?;
    let body = bytes.get(start..need).ok_or_else(short)?;
    let mut data = Vec::with_capacity(w * h);
    for px in body.chunks_exact(depth * wide) {
        let at = |i: usize| {
            let v = if wide == 2 {
                usize::from(px[2 * i]) << 8 | usize::from(px[2 * i + 1])
            } else {
                usize::from(px[i])
            };
            scale(v, max)
        };
        data.push(match depth {
            1 => at(0),
            2 => over_paper(at(0), at(1)),
            3 => luma(at(0), at(1), at(2)),
            _ => over_paper(luma(at(0), at(1), at(2)), at(3)),
        });
    }
    Gray::new(w, h, data)
}

// ---------------------------------------------------------------- TGA

/// Whether the header could be the one of a TGA (the format has no signature of its own).
pub fn looks_like_tga(bytes: &[u8]) -> bool {
    if bytes.len() < 18 {
        return false;
    }
    let (cmap, kind, bpp) = (bytes[1], bytes[2], bytes[16]);
    let size = |a: usize| u16::from_le_bytes([bytes[a], bytes[a + 1]]);
    let kind_ok = match kind {
        1 | 9 => cmap == 1 && bpp == 8 && matches!(bytes[7], 15 | 16 | 24 | 32),
        2 | 10 => cmap <= 1 && matches!(bpp, 15 | 16 | 24 | 32),
        3 | 11 => cmap == 0 && matches!(bpp, 8 | 16),
        _ => false,
    };
    kind_ok && size(12) > 0 && size(14) > 0 && bytes[17] & 0xC0 == 0
}

/// A colour of a TGA as grey: 15 and 16 bits hold five bits for each colour, 24 and 32 hold blue, green, red (and alpha).
fn tga_colour(px: &[u8], alpha_bits: u8) -> u8 {
    match px.len() {
        2 => {
            let v = u16::from_le_bytes([px[0], px[1]]);
            let five = |s: u16| ((v >> s) & 31) as u8 * 8 + (((v >> s) & 31) as u8 >> 2);
            luma(five(10), five(5), five(0))
        }
        3 => luma(px[2], px[1], px[0]),
        _ => {
            let v = luma(px[2], px[1], px[0]);
            if alpha_bits > 0 {
                over_paper(v, px[3])
            } else {
                v
            }
        }
    }
}

/// Reads a TGA: true colour, grey or with a palette, not compressed or run-length coded, from any corner.
pub fn from_tga(bytes: &[u8], max_pixels: usize) -> Result<Gray, String> {
    if !looks_like_tga(bytes) {
        return Err(refused("this is not a TGA of a kind that is read"));
    }
    let le = |a: usize| usize::from(u16::from_le_bytes([bytes[a], bytes[a + 1]]));
    let (id, cmap, kind) = (usize::from(bytes[0]), bytes[1], bytes[2]);
    let (first, entries, entry_bytes) = (le(3), le(5), usize::from(bytes[7]).div_ceil(8));
    let (w, h, bpp, desc) = (le(12), le(14), usize::from(bytes[16]), bytes[17]);
    claim(w, h, max_pixels)?;
    let mut at = 18 + id;
    let mut palette: Vec<u8> = Vec::new();
    if cmap == 1 {
        let len = entries * entry_bytes;
        let table = bytes.get(at..at + len).ok_or_else(short)?;
        at += len;
        if matches!(kind, 1 | 9) {
            palette = table
                .chunks_exact(entry_bytes)
                .map(|px| tga_colour(px, desc & 15))
                .collect();
        }
    }
    let size = bpp.div_ceil(8);
    let grey = matches!(kind, 3 | 11);
    let value = |px: &[u8]| -> Result<u8, String> {
        if grey {
            Ok(if px.len() == 2 {
                over_paper(px[0], px[1])
            } else {
                px[0]
            })
        } else if matches!(kind, 1 | 9) {
            usize::from(px[0])
                .checked_sub(first)
                .and_then(|i| palette.get(i).copied())
                .ok_or_else(|| damaged("a dot names a colour that the palette does not have"))
        } else {
            Ok(tga_colour(px, desc & 15))
        }
    };
    let total = w * h;
    let mut flat = Vec::with_capacity(total);
    if kind >= 9 {
        while flat.len() < total {
            let head = *bytes.get(at).ok_or_else(short)?;
            at += 1;
            let n = usize::from(head & 127) + 1;
            if n > total - flat.len() {
                return Err(damaged("a run goes past the end of the picture"));
            }
            if head & 128 != 0 {
                let v = value(bytes.get(at..at + size).ok_or_else(short)?)?;
                at += size;
                flat.resize(flat.len() + n, v);
            } else {
                for _ in 0..n {
                    flat.push(value(bytes.get(at..at + size).ok_or_else(short)?)?);
                    at += size;
                }
            }
        }
    } else {
        let body = bytes.get(at..at + total * size).ok_or_else(short)?;
        for px in body.chunks_exact(size) {
            flat.push(value(px)?);
        }
    }
    // the rows are stored from the bottom and from the left unless the descriptor says otherwise
    let (top, right) = (desc & 0x20 != 0, desc & 0x10 != 0);
    let mut data = Vec::with_capacity(total);
    for y in 0..h {
        let row = if top { y } else { h - 1 - y };
        for x in 0..w {
            let column = if right { w - 1 - x } else { x };
            data.push(flat[row * w + column]);
        }
    }
    Gray::new(w, h, data)
}

// ---------------------------------------------------------------- QOI

/// Reads a QOI picture (three or four channels).
pub fn from_qoi(bytes: &[u8], max_pixels: usize) -> Result<Gray, String> {
    if bytes.len() < 14 || !bytes.starts_with(b"qoif") {
        return Err(damaged("the QOI has no header"));
    }
    let be = |a: usize| {
        u32::from_be_bytes([bytes[a], bytes[a + 1], bytes[a + 2], bytes[a + 3]]) as usize
    };
    let (w, h) = (be(4), be(8));
    claim(w, h, max_pixels)?;
    let total = w * h;
    // a byte gives at most 62 dots: a header that claims more than the file can hold is refused before it is allocated
    if (bytes.len() - 14).saturating_mul(62) < total {
        return Err(short());
    }
    let mut data = Vec::with_capacity(total);
    let mut seen = [[0u8; 4]; 64];
    let mut px = [0u8, 0, 0, 255];
    let mut at = 14;
    let mut next = || -> Result<u8, String> {
        let v = *bytes.get(at).ok_or_else(short)?;
        at += 1;
        Ok(v)
    };
    while data.len() < total {
        let op = next()?;
        let mut run = 1usize;
        match op {
            0xFE => (px[0], px[1], px[2]) = (next()?, next()?, next()?),
            0xFF => px = [next()?, next()?, next()?, next()?],
            _ => match op >> 6 {
                0 => px = seen[usize::from(op & 63)],
                1 => {
                    for (c, s) in px.iter_mut().zip([4u8, 2, 0]) {
                        *c = c.wrapping_add((op >> s) & 3).wrapping_sub(2);
                    }
                }
                2 => {
                    let dg = (op & 63).wrapping_sub(32);
                    let other = next()?;
                    px[0] = px[0].wrapping_add(dg.wrapping_add(other >> 4).wrapping_sub(8));
                    px[1] = px[1].wrapping_add(dg);
                    px[2] = px[2].wrapping_add(dg.wrapping_add(other & 15).wrapping_sub(8));
                }
                _ => run = usize::from(op & 63) + 1,
            },
        }
        let hash = (usize::from(px[0]) * 3
            + usize::from(px[1]) * 5
            + usize::from(px[2]) * 7
            + usize::from(px[3]) * 11)
            % 64;
        seen[hash] = px;
        let v = over_paper(luma(px[0], px[1], px[2]), px[3]);
        data.resize((data.len() + run).min(total), v);
    }
    Gray::new(w, h, data)
}

// ---------------------------------------------------------------- TIFF

struct Tiff<'a> {
    bytes: &'a [u8],
    big: bool,
}

impl Tiff<'_> {
    fn u16(&self, at: usize) -> Result<usize, String> {
        let b = self.bytes.get(at..at + 2).ok_or_else(short)?;
        let v = [b[0], b[1]];
        Ok(usize::from(if self.big {
            u16::from_be_bytes(v)
        } else {
            u16::from_le_bytes(v)
        }))
    }

    fn u32(&self, at: usize) -> Result<usize, String> {
        let b = self.bytes.get(at..at + 4).ok_or_else(short)?;
        let v = [b[0], b[1], b[2], b[3]];
        Ok(if self.big {
            u32::from_be_bytes(v)
        } else {
            u32::from_le_bytes(v)
        } as usize)
    }

    /// The values of an entry of the directory (bytes, shorts or longs), at most `most` of them.
    fn values(&self, entry: usize, most: usize) -> Result<Vec<usize>, String> {
        let kind = self.u16(entry + 2)?;
        let n = self.u32(entry + 4)?;
        let size = match kind {
            1 => 1,
            3 => 2,
            4 => 4,
            _ => return Err(refused("a value of the TIFF is of a type that is not read")),
        };
        if n > most {
            return Err(damaged("a list of the TIFF is longer than it can be"));
        }
        let at = if n * size <= 4 {
            entry + 8
        } else {
            self.u32(entry + 8)?
        };
        (0..n)
            .map(|i| match size {
                1 => self
                    .bytes
                    .get(at + i)
                    .map(|&v| usize::from(v))
                    .ok_or_else(short),
                2 => self.u16(at + 2 * i),
                _ => self.u32(at + 4 * i),
            })
            .collect()
    }
}

/// PackBits: at most `want` bytes.
fn unpack_bits(src: &[u8], want: usize, out: &mut Vec<u8>) -> Result<(), String> {
    let end = out.len() + want;
    let mut at = 0;
    while out.len() < end {
        let head = *src.get(at).ok_or_else(short)? as i8;
        at += 1;
        if head >= 0 {
            let n = head as usize + 1;
            let run = src.get(at..at + n).ok_or_else(short)?;
            out.extend_from_slice(run);
            at += n;
        } else if head != -128 {
            let n = 1 + (-(head as isize)) as usize;
            let v = *src.get(at).ok_or_else(short)?;
            at += 1;
            out.resize(out.len() + n, v);
        }
    }
    out.truncate(end);
    Ok(())
}

/// The LZW of a TIFF: codes from the high bit, 9 to 12 bits wide, 256 clears and 257 ends; at most `want` bytes.
fn unpack_lzw(src: &[u8], want: usize, out: &mut Vec<u8>) -> Result<(), String> {
    let end = out.len() + want;
    let bad = || damaged("the LZW data of the TIFF is damaged");
    // each entry: where its text starts in `out` and how long it is
    let mut table: Vec<(usize, usize)> = Vec::with_capacity(4096);
    let (mut bits, mut held, mut at, mut width) = (0u32, 0u32, 0usize, 9u32);
    let mut last: Option<(usize, usize)> = None;
    while out.len() < end {
        while held < width {
            bits = (bits << 8) | u32::from(*src.get(at).ok_or_else(short)?);
            at += 1;
            held += 8;
        }
        let code = ((bits >> (held - width)) & ((1 << width) - 1)) as usize;
        held -= width;
        if code == 256 {
            table.clear();
            width = 9;
            last = None;
            continue;
        }
        if code == 257 {
            break;
        }
        let start = out.len();
        if code < 256 {
            out.push(code as u8);
        } else if let Some(&(from, len)) = table.get(code - 258) {
            out.extend_from_within(from..from + len);
        } else if code - 258 == table.len() {
            let (from, len) = last.ok_or_else(bad)?;
            out.extend_from_within(from..from + len);
            let first = out[from];
            out.push(first);
        } else {
            return Err(bad());
        }
        if let Some((from, len)) = last {
            if table.len() + 258 >= 4096 {
                return Err(bad());
            }
            // the text of the one before and the first byte of this one, which stand together in the output
            table.push((from, len + 1));
            // the width grows one code early, as the writers of the format do it
            if table.len() + 258 >= (1 << width) - 1 && width < 12 {
                width += 1;
            }
        }
        last = Some((start, out.len() - start));
    }
    if out.len() < end {
        return Err(short());
    }
    out.truncate(end);
    Ok(())
}

/// Reads the first picture of a TIFF: black and white, grey or with a palette of 1, 4 or 8 bits (grey also of 16), or colour of 8 bits, with or without alpha, in strips that are not
/// compressed or are PackBits or LZW. Tiles, separate planes and other compressions are refused.
pub fn from_tiff(bytes: &[u8], max_pixels: usize) -> Result<Gray, String> {
    let big = match bytes.get(..4) {
        Some(b"II*\0") => false,
        Some(b"MM\0*") => true,
        _ => return Err(damaged("the TIFF has no header")),
    };
    let t = Tiff { bytes, big };
    let directory = t.u32(4)?;
    let entries = t.u16(directory)?;
    let (mut w, mut h, mut bits, mut compression, mut photometric) = (0, 0, 1, 1, None);
    let (mut spp, mut rows, mut planar, mut predictor, mut orientation) = (1, usize::MAX, 1, 1, 1);
    let mut ink_set = 1;
    let (mut offsets, mut counts, mut map, mut alpha) = (Vec::new(), Vec::new(), Vec::new(), false);
    let mut premultiplied = false;
    for i in 0..entries {
        let e = directory + 2 + 12 * i;
        let tag = t.u16(e)?;
        let one =
            || -> Result<usize, String> { t.values(e, 8)?.first().copied().ok_or_else(short) };
        match tag {
            256 => w = one()?,
            257 => h = one()?,
            258 => {
                let all = t.values(e, 8)?;
                bits = all.first().copied().ok_or_else(short)?;
                if all.iter().any(|&b| b != bits) {
                    return Err(refused("the colours of the TIFF have different depths"));
                }
            }
            259 => compression = one()?,
            262 => photometric = Some(one()?),
            273 => offsets = t.values(e, 1 << 20)?,
            274 => orientation = one()?,
            277 => spp = one()?,
            278 => rows = one()?,
            279 => counts = t.values(e, 1 << 20)?,
            284 => planar = one()?,
            317 => predictor = one()?,
            320 => map = t.values(e, 3 * 256)?,
            332 => ink_set = one()?,
            322..=325 => return Err(refused("a TIFF in tiles is not read")),
            338 => {
                let kind = one()?;
                alpha = matches!(kind, 1 | 2);
                premultiplied = kind == 1;
            }
            _ => {}
        }
    }
    // the directory ends with the place of the next one: a file cut before it is cut short
    t.u32(directory + 2 + 12 * entries)?;
    let photometric = photometric.ok_or_else(|| damaged("the TIFF does not say its colours"))?;
    claim(w, h, max_pixels)?;
    let kind_ok = match photometric {
        0 | 1 => matches!(bits, 1 | 4 | 8 | 16) && (spp == 1 || (spp == 2 && bits == 8)),
        2 => matches!(bits, 8 | 16) && matches!(spp, 3 | 4),
        3 => matches!(bits, 4 | 8) && spp == 1 && map.len() == 3 << bits,
        // cyan, magenta, yellow and black; other sets of inks are not read
        5 => bits == 8 && spp == 4 && ink_set == 1,
        _ => false,
    };
    if !kind_ok || planar != 1 {
        return Err(refused(
            "the colours or the planes of the TIFF are not read",
        ));
    }
    if !matches!(compression, 1 | 5 | 32773) {
        return Err(refused(
            "the TIFF is compressed in a way that is not read (only PackBits and LZW)",
        ));
    }
    if predictor != 1 && !(predictor == 2 && bits == 8) {
        return Err(refused("the predictor of the TIFF is not read"));
    }
    let stride = (w * spp * bits).div_ceil(8);
    let rows = rows.clamp(1, h);
    let strips = h.div_ceil(rows);
    if offsets.len() < strips || counts.len() < strips {
        return Err(damaged("the TIFF has fewer strips than its height needs"));
    }
    let total = stride.checked_mul(h).ok_or_else(short)?;
    // no strip can give more than a few thousand bytes for each one it holds
    if bytes.len().saturating_mul(4096) < total {
        return Err(short());
    }
    let mut raw = Vec::with_capacity(total);
    for s in 0..strips {
        let want = stride * rows.min(h - s * rows);
        let src = bytes
            .get(offsets[s]..offsets[s].saturating_add(counts[s]))
            .ok_or_else(short)?;
        match compression {
            1 => raw.extend_from_slice(src.get(..want).ok_or_else(short)?),
            5 => unpack_lzw(src, want, &mut raw)?,
            _ => unpack_bits(src, want, &mut raw)?,
        }
    }
    let mut data = Vec::with_capacity(w * h);
    for row in raw.chunks_mut(stride) {
        if predictor == 2 {
            for i in spp..w * spp {
                row[i] = row[i].wrapping_add(row[i - spp]);
            }
        }
        for x in 0..w {
            let sample = |k: usize| -> u8 {
                let i = x * spp + k;
                match bits {
                    1 => (row[i / 8] >> (7 - i % 8)) & 1,
                    4 => (row[i / 2] >> (4 * (1 - i % 2))) & 15,
                    8 => row[i],
                    _ => row[2 * i + usize::from(!big)],
                }
            };
            let full = |v: u8| match bits {
                1 => v * 255,
                4 => v * 17,
                _ => v,
            };
            data.push(match photometric {
                2 => {
                    let v = luma(sample(0), sample(1), sample(2));
                    if spp == 4 && alpha && premultiplied {
                        // the colours already carry the alpha: only the paper behind is added
                        v.saturating_add(255 - sample(3))
                    } else if spp == 4 && alpha {
                        over_paper(v, sample(3))
                    } else {
                        v
                    }
                }
                5 => {
                    let paper = 255 - u32::from(sample(3));
                    let c = |k: usize| ((255 - u32::from(sample(k))) * paper / 255) as u8;
                    luma(c(0), c(1), c(2))
                }
                3 => {
                    let (i, n) = (usize::from(sample(0)), 1usize << bits);
                    let c = |plane: usize| (map[plane * n + i] >> 8) as u8;
                    luma(c(0), c(1), c(2))
                }
                p => {
                    let v = full(sample(0));
                    let v = if p == 0 { 255 - v } else { v };
                    if spp == 2 && alpha && premultiplied {
                        // with white as zero the ink already carries the alpha: it is right as it is
                        if p == 0 {
                            v
                        } else {
                            v.saturating_add(255 - sample(1))
                        }
                    } else if spp == 2 && alpha {
                        over_paper(v, sample(1))
                    } else {
                        v
                    }
                }
            });
        }
    }
    let g = Gray::new(w, h, data)?;
    crate::picfmt::upright(g, orientation)
}
