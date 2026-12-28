// =============================================================================
// EH3D-PHOENIX-LASER - tests/images_more.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The other picture formats (PBM, PPM, PAM, TGA, QOI, TIFF) and the orientation of Exif, on pictures written byte by byte for these tests.

use eh3d_phoenix_laser::lbrn2_pic::{CODE_DATA, CODE_FORMAT, CODE_PIXELS};
use eh3d_phoenix_laser::picfmt::{exif_orientation, from_any, sniff, Format};

const MAX: usize = 1_000_000;

fn grey(bytes: &[u8]) -> (usize, usize, Vec<u8>) {
    let g = from_any(bytes, MAX).unwrap();
    (g.w, g.h, g.data.clone())
}

/// Every cut of a good file is an error and never a panic.
fn cuts_are_errors(file: &[u8]) {
    for n in 0..file.len() {
        assert!(from_any(&file[..n], MAX).is_err(), "cut at {n}");
    }
}

#[test]
fn a_pbm_in_text_and_in_bits() {
    let text = b"P1\n# a note\n3 2\n101\n0 1 0\n";
    assert_eq!(sniff(text), Format::Pnm);
    assert_eq!(grey(text), (3, 2, vec![0, 255, 0, 255, 0, 255]));
    let mut bits = b"P4\n10 2\n".to_vec();
    bits.extend([0b1010_0000, 0b0100_0000, 0, 0]);
    let (w, h, data) = grey(&bits);
    assert_eq!((w, h), (10, 2));
    assert_eq!(&data[..10], &[0, 255, 0, 255, 255, 255, 255, 255, 255, 0]);
    assert!(data[10..].iter().all(|&v| v == 255));
    cuts_are_errors(&bits);
}

#[test]
fn a_ppm_in_text_and_in_bytes_becomes_grey() {
    let text = b"P3\n2 1\n15\n15 15 15  15 0 0\n";
    assert_eq!(grey(text), (2, 1, vec![255, 76]));
    let mut raw = b"P6\n2 1\n255\n".to_vec();
    raw.extend([0, 255, 0, 0, 0, 255]);
    assert_eq!(grey(&raw), (2, 1, vec![150, 29]));
    cuts_are_errors(&raw);
    let mut wide = b"P6\n1 1\n65535\n".to_vec();
    wide.extend([255; 6]);
    assert_eq!(grey(&wide), (1, 1, vec![255]));
}

#[test]
fn a_pam_with_alpha_is_seen_over_paper() {
    let mut f =
        b"P7\nWIDTH 2\nHEIGHT 1\nDEPTH 2\nMAXVAL 255\nTUPLTYPE GRAYSCALE_ALPHA\nENDHDR\n".to_vec();
    f.extend([0, 255, 0, 0]);
    assert_eq!(grey(&f), (2, 1, vec![0, 255]));
    cuts_are_errors(&f);
}

fn tga(kind: u8, bpp: u8, desc: u8, w: u16, h: u16, body: &[u8]) -> Vec<u8> {
    let mut f = vec![0, 0, kind, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    f.extend(w.to_le_bytes());
    f.extend(h.to_le_bytes());
    f.extend([bpp, desc]);
    f.extend(body);
    f
}

#[test]
fn a_tga_is_read_from_the_bottom_from_the_top_and_run_length_coded() {
    // grey, stored from the bottom: the first row of the file is the lower one
    let f = tga(3, 8, 0, 2, 2, &[10, 20, 30, 40]);
    assert_eq!(sniff(&f), Format::Tga);
    assert_eq!(grey(&f), (2, 2, vec![30, 40, 10, 20]));
    cuts_are_errors(&f);
    assert_eq!(
        grey(&tga(3, 8, 0x20, 2, 2, &[10, 20, 30, 40])).2,
        vec![10, 20, 30, 40]
    );
    // colour in runs: three blue dots, then one white one as it is
    let f = tga(10, 24, 0x20, 4, 1, &[0x82, 255, 0, 0, 0x00, 255, 255, 255]);
    assert_eq!(grey(&f), (4, 1, vec![29, 29, 29, 255]));
    cuts_are_errors(&f);
    // a run that goes past the picture
    assert!(from_any(&tga(11, 8, 0, 2, 1, &[0x85, 1]), MAX)
        .unwrap_err()
        .starts_with(CODE_DATA));
}

#[test]
fn a_qoi_with_every_kind_of_step() {
    let mut f = b"qoif".to_vec();
    f.extend(5u32.to_be_bytes());
    f.extend(1u32.to_be_bytes());
    f.extend([3, 0]);
    // a colour, a small step up, a run of two and the colour seen before
    f.extend([
        0xFE,
        100,
        100,
        100,
        0x40 | 0b11_11_11,
        0xC1,
        (100 * 3 + 100 * 5 + 100 * 7 + 255 * 11) as u8 & 63,
    ]);
    f.extend([0, 0, 0, 0, 0, 0, 0, 1]);
    assert_eq!(sniff(&f), Format::Qoi);
    let (w, h, data) = grey(&f);
    assert_eq!((w, h), (5, 1));
    assert_eq!(data[..4], [100, 101, 101, 101]);
    assert_eq!(data[4], 100);
    for n in 0..f.len() - 8 {
        assert!(from_any(&f[..n], MAX).is_err(), "cut at {n}");
    }
}

/// A TIFF of one strip: the entries (tag, type, count, value) and the data of the strip after the header.
fn tiff(big: bool, entries: &[(u16, u16, u32, u32)], strip: &[u8]) -> Vec<u8> {
    let w16 = |v: u16| {
        if big {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        }
    };
    let w32 = |v: u32| {
        if big {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        }
    };
    let mut f = if big {
        b"MM\0*".to_vec()
    } else {
        b"II*\0".to_vec()
    };
    f.extend(w32(8 + strip.len() as u32));
    f.extend(strip);
    let mut all = entries.to_vec();
    all.push((273, 4, 1, 8));
    all.push((279, 4, 1, strip.len() as u32));
    all.sort_unstable();
    f.extend(w16(all.len() as u16));
    for (tag, kind, n, v) in all {
        f.extend(w16(tag));
        f.extend(w16(kind));
        f.extend(w32(n));
        if kind == 3 && n == 1 {
            f.extend(w16(v as u16));
            f.extend([0, 0]);
        } else {
            f.extend(w32(v));
        }
    }
    f.extend(w32(0));
    f
}

fn basic(
    w: u32,
    h: u32,
    bits: u32,
    photometric: u32,
    compression: u32,
) -> Vec<(u16, u16, u32, u32)> {
    vec![
        (256, 3, 1, w),
        (257, 3, 1, h),
        (258, 3, 1, bits),
        (259, 3, 1, compression),
        (262, 3, 1, photometric),
    ]
}

#[test]
fn a_tiff_of_either_byte_order_not_compressed_packbits_and_lzw() {
    for big in [false, true] {
        let f = tiff(big, &basic(2, 2, 8, 1, 1), &[1, 2, 3, 4]);
        assert_eq!(sniff(&f), Format::Tiff);
        assert_eq!(grey(&f), (2, 2, vec![1, 2, 3, 4]));
        cuts_are_errors(&f);
    }
    // black and white where 0 is white
    let f = tiff(false, &basic(8, 1, 1, 0, 1), &[0b1000_0001]);
    assert_eq!(grey(&f).2, vec![0, 255, 255, 255, 255, 255, 255, 0]);
    // PackBits: a run of three and two bytes as they are
    let f = tiff(false, &basic(5, 1, 8, 1, 32773), &[0xFE, 7, 0x01, 8, 9]);
    assert_eq!(grey(&f).2, vec![7, 7, 7, 8, 9]);
    cuts_are_errors(&f);
    // LZW: clear, 'A', 'B', the entry 258 (AB), 259 is not made yet, the end; the codes of 9 bits
    let codes: [u32; 5] = [256, 65, 66, 258, 257];
    let (mut bits, mut held, mut data) = (0u32, 0, Vec::new());
    for c in codes {
        bits = (bits << 9) | c;
        held += 9;
        while held >= 8 {
            data.push((bits >> (held - 8)) as u8);
            held -= 8;
        }
    }
    data.push((bits << (8 - held)) as u8);
    let f = tiff(false, &basic(4, 1, 8, 1, 5), &data);
    assert_eq!(grey(&f).2, vec![65, 66, 65, 66]);
    cuts_are_errors(&f);
}

#[test]
fn a_tiff_that_is_not_read_says_why() {
    let jpeg = tiff(false, &basic(1, 1, 8, 1, 7), &[0]);
    assert!(from_any(&jpeg, MAX).unwrap_err().starts_with(CODE_FORMAT));
    let tiled = tiff(false, &[(322, 3, 1, 8)], &[0]);
    assert!(from_any(&tiled, MAX).unwrap_err().starts_with(CODE_FORMAT));
    let huge = tiff(false, &basic(60000, 60000, 8, 1, 1), &[0]);
    assert!(from_any(&huge, MAX).unwrap_err().starts_with(CODE_PIXELS));
}

#[test]
fn a_header_that_claims_too_much_is_refused() {
    for f in [
        b"P4\n100000 100000\n".to_vec(),
        b"P3\n1000 1000\n255\n0 0 0".to_vec(),
        tga(2, 24, 0, 60000, 60000, &[]),
    ] {
        assert!(from_any(&f, MAX).is_err());
    }
}

#[test]
fn the_orientation_of_exif_turns_a_jpeg() {
    let plain = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/grey_base.jpg"
    ))
    .unwrap();
    assert_eq!(exif_orientation(&plain), None);
    let stored = from_any(&plain, MAX).unwrap();
    let with = |o: u8| {
        let mut seg = b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".to_vec();
        seg.extend([o, 0, 0, 0, 0, 0, 0]);
        let mut f = plain[..2].to_vec();
        f.extend([0xFF, 0xE1]);
        f.extend((seg.len() as u16 + 2).to_be_bytes());
        f.extend(seg);
        f.extend(&plain[2..]);
        f
    };
    // 3: half a turn
    assert_eq!(exif_orientation(&with(3)), Some(3));
    let half = from_any(&with(3), MAX).unwrap();
    assert_eq!(
        half.data,
        stored.data.iter().rev().copied().collect::<Vec<_>>()
    );
    // 6: a quarter turn to the right: the sides change places and the left column of the stored picture becomes the top row
    let quarter = from_any(&with(6), MAX).unwrap();
    assert_eq!((quarter.w, quarter.h), (stored.h, stored.w));
    assert_eq!(quarter.at(0, 0), stored.at(0, stored.h - 1));
    assert_eq!(quarter.at(quarter.w - 1, 0), stored.at(0, 0));
    // a number that is not an orientation leaves the picture as it is stored
    assert_eq!(from_any(&with(9), MAX).unwrap().data, stored.data);
}

#[test]
fn a_tiff_in_the_four_inks_of_print_and_one_of_sixteen_bits_give_their_grey() {
    let mut cmyk = basic(2, 1, 8, 5, 1);
    cmyk.push((277, 3, 1, 4));
    // no ink is paper, full black is black
    let f = tiff(false, &cmyk, &[0, 0, 0, 0, 0, 0, 0, 255]);
    assert_eq!(grey(&f), (2, 1, vec![255, 0]));
    cuts_are_errors(&f);
    // another set of inks is not read
    let mut other = cmyk.clone();
    other.push((332, 3, 1, 2));
    let f = tiff(false, &other, &[0; 8]);
    assert!(from_any(&f, MAX).unwrap_err().starts_with(CODE_FORMAT));
    let mut deep = basic(2, 1, 16, 2, 1);
    deep.push((277, 3, 1, 3));
    let f = tiff(false, &deep, &[0, 255, 0, 255, 0, 255, 0, 0, 0, 0, 0, 0]);
    assert_eq!(grey(&f), (2, 1, vec![255, 0]));
}
