// =============================================================================
// EH3D-PHOENIX-LASER - tests/readings_and_exports.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What a file is read as and what is written from it: pictures with transparency, lengths in percent, layer names, projects of another laser program, post-processors and the frame.

use eh3d_phoenix_laser::export::to_dxf;
use eh3d_phoenix_laser::frame::{gcode, Frame};
use eh3d_phoenix_laser::lang::Lang;
use eh3d_phoenix_laser::lbrn2::read_project;
use eh3d_phoenix_laser::picfmt::{from_any, from_bmp};
use eh3d_phoenix_laser::postproc::Post;
use eh3d_phoenix_laser::presets::{Binding, Book, Target};
use eh3d_phoenix_laser::svg::read_svg;
use eh3d_phoenix_laser::vector::ReadOptions;
use eh3d_phoenix_laser::window::Window;
use std::fs;

fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100mm\" height=\"100mm\" viewBox=\"0 0 100 100\">{body}</svg>")
}

#[test]
fn layers_with_names_that_are_not_latin_stay_apart_in_a_dxf() {
    let text = svg(
        "<path d=\"M0 0 L10 0\" stroke=\"#f00\"/><path d=\"M0 5 L10 5\" stroke=\"#00f\"/>",
    );
    let mut d = read_svg(text.as_bytes(), &ReadOptions::default()).unwrap();
    d.shapes[0].layer = "切割".to_string();
    d.shapes[1].layer = "雕刻".to_string();
    let dxf = to_dxf(&d);
    assert_eq!(dxf.matches("0\nLAYER\n2\n").count(), 2, "{dxf}");
}

#[test]
fn a_description_that_starts_the_laser_has_to_end_it() {
    assert!(Post::from_text("base = marlin\nend = M400\n").is_err());
    assert!(Post::from_text("base = marlin\nend = M5|M400\n").is_ok());
    assert!(Post::from_text("base = smoothie\nend = M400\n").is_ok());
}

#[test]
fn a_layer_that_fills_and_cuts_says_that_the_outline_is_not_cut() {
    let project = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<LightBurnProject FormatVersion=\"1\">\n<CutSetting type=\"Scan+Cut\">\n<index Value=\"0\"/>\n</CutSetting>\n</LightBurnProject>\n";
    let p = read_project(project.as_bytes(), &ReadOptions::default()).unwrap();
    assert!(
        p.drawing.warnings.iter().any(|w| w.contains("Scan+Cut")),
        "{:?}",
        p.drawing.warnings
    );
}

#[test]
fn the_pilot_is_not_lit_while_the_head_stands_still() {
    let frame = Frame {
        lo: (5.0, 10.0),
        hi: (25.0, 30.0),
        feed_mm_min: 1000.0,
        laps: 1,
        s_max: 1000,
        pilot_s: 20,
    };
    let program = gcode(&frame, None).unwrap();
    assert!(program.contains("M3 S0\nG1 X25 Y10 S20\n"), "{program}");
    assert!(!program.contains("M3 S20"), "{program}");
}

#[test]
fn a_length_in_percent_is_not_read_as_zero() {
    let text = svg("<circle cx=\"50%\" cy=\"50%\" r=\"10\" stroke=\"#f00\"/>");
    let d = read_svg(text.as_bytes(), &ReadOptions::default()).unwrap();
    assert!(d.shapes.is_empty(), "{} shapes", d.shapes.len());
    assert!(
        d.warnings.iter().any(|w| w.contains("percent")),
        "{:?}",
        d.warnings
    );
}

#[test]
fn a_layer_with_a_slash_in_its_name_keeps_its_binding() {
    let mut book = Book::from_text(
        "[preset p]\nmaterial = m\nwhat = cut\npower = 5\nspeed = 5\npasses = 1\n",
    )
    .unwrap();
    book.bindings.push(Binding {
        target: Target::layer("a/b"),
        preset: "p".to_string(),
        linked: true,
    });
    let again = Book::from_text(&book.to_text().unwrap()).unwrap();
    assert_eq!(again.bindings[0].target, Target::layer("a/b"));
}

#[test]
fn the_transparent_part_of_a_bmp_of_32_bits_is_paper() {
    let mut file = b"BM".to_vec();
    file.extend(62u32.to_le_bytes());
    file.extend([0; 4]);
    file.extend(54u32.to_le_bytes());
    file.extend(40u32.to_le_bytes());
    file.extend(2i32.to_le_bytes());
    file.extend(1i32.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(32u16.to_le_bytes());
    file.extend([0; 24]);
    // a dot that is not there, then a black one that is
    file.extend([0, 0, 0, 0, 0, 0, 0, 255]);
    assert_eq!(from_bmp(&file, 100).unwrap().data, [255, 0]);
}

#[test]
fn a_tiff_with_its_colours_already_multiplied_is_not_multiplied_again() {
    let strip = [128u8, 128];
    // tag, type, value: width, height, bits, compression, photometric, strip, samples, strip length, extra sample
    let entries: [(u16, u16, u32); 9] = [
        (256, 3, 1),
        (257, 3, 1),
        (258, 3, 8),
        (259, 3, 1),
        (262, 3, 1),
        (273, 4, 8),
        (277, 3, 2),
        (279, 4, 2),
        (338, 3, 1),
    ];
    let mut file = b"II*\0".to_vec();
    file.extend(10u32.to_le_bytes());
    file.extend(strip);
    file.extend(9u16.to_le_bytes());
    for (tag, kind, value) in entries {
        file.extend(tag.to_le_bytes());
        file.extend(kind.to_le_bytes());
        file.extend(1u32.to_le_bytes());
        file.extend(value.to_le_bytes());
    }
    file.extend(0u32.to_le_bytes());
    assert_eq!(from_any(&file, 100).unwrap().data, [255]);
}

#[test]
fn a_program_that_is_opened_is_drawn_where_it_goes() {
    let dir = std::env::temp_dir().join(format!("eh3d-laser-opened-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("inch.nc");
    fs::write(&file, "G20\nG90\nF10\nG0 X0 Y0\nM3 S500\nG1X1Y0\nM5\nM2\n").unwrap();
    let mut w = Window::new(Lang::En);
    assert!(w.open_gcode(&file), "{:?}", w.status);
    let far = w.segs.iter().map(|s| s.x1).fold(0.0, f64::max);
    assert!((far - 25.4).abs() < 1e-6, "{far}");
    let _ = fs::remove_dir_all(&dir);
}
