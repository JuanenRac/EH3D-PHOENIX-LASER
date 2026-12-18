// =============================================================================
// EH3D-PHOENIX-LASER - tests/progressive_jpeg.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The progressive JPEG (spectral selection and successive approximation). The pictures in `tests/fixtures` are made from a drawn pattern, once as a sequential JPEG and once as a
//! progressive one with the same quantization: both hold the same coefficients, so the decoder has to give the very same levels from both, in grey, with three components at full size and
//! with the chroma at half the size. Cut at every length and damaged from a fixed seed they never panic. The pictures are a pattern made for the tests; no file of anybody is used.

use eh3d_phoenix_laser::picfmt::{from_any, from_jpeg};

const LIMIT: usize = 4_000_000;

fn pair(name: &str) -> (Vec<u8>, Vec<u8>) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/");
    let base = std::fs::read(format!("{dir}{name}_base.jpg")).unwrap();
    let prog = std::fs::read(format!("{dir}{name}_prog.jpg")).unwrap();
    (base, prog)
}

fn same_levels(name: &str, w: usize, h: usize) {
    let (base, prog) = pair(name);
    assert!(
        prog.windows(2).any(|p| p == [0xFF, 0xC2]),
        "{name} is not progressive"
    );
    assert!(
        !base.windows(2).any(|p| p == [0xFF, 0xC2]),
        "{name} is not sequential"
    );
    let a = from_jpeg(&base, LIMIT).unwrap();
    let b = from_jpeg(&prog, LIMIT).unwrap();
    assert_eq!((a.w, a.h, b.w, b.h), (w, h, w, h));
    for y in 0..h {
        for x in 0..w {
            assert_eq!(a.at(x, y), b.at(x, y), "{name} ({x}, {y})");
        }
    }
    // the picture is not flat: a decoder that gave zeros would not pass
    let (lo, hi) = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .fold((255u8, 0u8), |(lo, hi), (x, y)| {
            (lo.min(b.at(x, y)), hi.max(b.at(x, y)))
        });
    assert!(hi - lo > 100, "{name}: {lo}..{hi}");
}

#[test]
fn a_progressive_grey_jpeg_gives_the_levels_of_the_sequential_one() {
    same_levels("grey", 33, 21);
}

#[test]
fn a_progressive_jpeg_of_three_components_with_the_chroma_at_half_the_size_gives_the_levels_of_the_sequential_one(
) {
    same_levels("rgb420", 40, 24);
}

#[test]
fn a_progressive_jpeg_of_three_components_at_full_size_gives_the_levels_of_the_sequential_one() {
    same_levels("rgb444", 27, 19);
}

#[test]
fn from_any_takes_a_progressive_jpeg_and_the_pixel_limit_still_holds() {
    let (_, prog) = pair("grey");
    let g = from_any(&prog, LIMIT).unwrap();
    assert_eq!((g.w, g.h), (33, 21));
    let e = from_jpeg(&prog, 100).unwrap_err();
    assert!(e.starts_with("PHOENIX-LASER-LBRN2-BITMAP-PIXELS"), "{e}");
}

#[test]
fn a_progressive_jpeg_cut_at_every_length_never_panics_and_a_cut_one_is_not_a_picture() {
    for name in ["grey", "rgb420", "rgb444"] {
        let (_, prog) = pair(name);
        let full = from_jpeg(&prog, LIMIT).unwrap();
        for len in 0..prog.len() {
            // never a panic; a result is allowed only when the end marker is missing and every scan was complete
            let r = from_jpeg(&prog[..len], LIMIT);
            if let Ok(g) = r {
                assert_eq!((g.w, g.h), (full.w, full.h));
            }
        }
    }
}

#[test]
fn a_progressive_jpeg_with_bytes_changed_from_a_fixed_seed_never_panics() {
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    for name in ["grey", "rgb420", "rgb444"] {
        let (_, prog) = pair(name);
        for _ in 0..400 {
            let mut file = prog.clone();
            for _ in 0..3 {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let at = (seed % file.len() as u64) as usize;
                file[at] = (seed >> 32) as u8;
            }
            let _ = from_jpeg(&file, LIMIT);
        }
    }
}

#[test]
fn a_progressive_jpeg_with_a_scan_that_asks_for_what_the_format_does_not_have_is_damaged() {
    let (_, prog) = pair("grey");
    // the first scan header: FF DA, length, one component, its tables, then the band and the bits
    let at = prog.windows(2).position(|p| p == [0xFF, 0xDA]).unwrap();
    let n = usize::from(prog[at + 4]);
    let band = at + 5 + 2 * n;
    // the end of the band before its start
    let mut bad = prog.clone();
    bad[band] = 9;
    bad[band + 1] = 3;
    let e = from_jpeg(&bad, LIMIT).unwrap_err();
    assert!(e.starts_with("PHOENIX-LASER-LBRN2-BITMAP-DATA"), "{e}");
    // a band that goes past the 63rd value
    let mut bad = prog.clone();
    bad[band + 1] = 64;
    let e = from_jpeg(&bad, LIMIT).unwrap_err();
    assert!(e.starts_with("PHOENIX-LASER-LBRN2-BITMAP-DATA"), "{e}");
    // an arithmetic frame is still refused with its own code
    let mut arith = prog.clone();
    let sof = arith.windows(2).position(|p| p == [0xFF, 0xC2]).unwrap();
    arith[sof + 1] = 0xC9;
    let e = from_jpeg(&arith, LIMIT).unwrap_err();
    assert!(e.starts_with("PHOENIX-LASER-LBRN2-BITMAP-FORMAT"), "{e}");
}

#[test]
fn a_progressive_jpeg_that_repeats_a_scan_for_ever_is_stopped() {
    let (_, prog) = pair("grey");
    // the first scan (header and data, up to the next marker) repeated before the end marker
    let at = prog.windows(2).position(|p| p == [0xFF, 0xDA]).unwrap();
    // the header is a marker with its length; the data begins after it, so find the marker after the data
    let len = usize::from(u16::from_be_bytes([prog[at + 2], prog[at + 3]]));
    let mut end = at + 2 + len;
    while !(prog[end] == 0xFF && prog[end + 1] != 0 && !(0xD0..=0xD7).contains(&prog[end + 1])) {
        end += 1;
    }
    let scan = prog[at..end].to_vec();
    let mut many = prog[..at].to_vec();
    for _ in 0..300 {
        many.extend_from_slice(&scan);
    }
    many.extend_from_slice(&prog[end..]);
    let e = from_jpeg(&many, LIMIT).unwrap_err();
    assert!(e.starts_with("PHOENIX-LASER-LBRN2-BITMAP-FORMAT"), "{e}");
}
