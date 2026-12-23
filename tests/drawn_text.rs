// =============================================================================
// EH3D-PHOENIX-LASER - tests/drawn_text.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The text of an SVG (`text`) and of a DXF (`TEXT` and `MTEXT`): the letters are drawn with the font of strokes of the program at the place, the height, the rotation and the alignment
//! that the file gives, the formatting codes of a DXF are taken out, and what cannot be drawn is left blank or skipped with a note. Every drawing here is written as text for the tests.

use eh3d_phoenix_laser::dxf::read_dxf;
use eh3d_phoenix_laser::svg::read_svg;
use eh3d_phoenix_laser::text::{for_drawing, DRAWING_MAX_CHARS};
use eh3d_phoenix_laser::vconfig::TextAlign;
use eh3d_phoenix_laser::vector::{Drawing, ReadOptions};

fn dxf(entities: &str) -> Drawing {
    let text = format!("0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n");
    read_dxf(text.as_bytes(), &ReadOptions::default()).unwrap()
}

fn svg(body: &str) -> Drawing {
    let text = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100mm\" height=\"50mm\" viewBox=\"0 0 100 50\">{body}</svg>"
    );
    read_svg(text.as_bytes(), &ReadOptions::default()).unwrap()
}

/// The box of every point of every shape: lowest x, lowest y, highest x and highest y.
fn bbox(d: &Drawing) -> (f64, f64, f64, f64) {
    let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for s in &d.shapes {
        for p in &s.pts {
            b = (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1));
        }
    }
    b
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn a_dxf_text_is_drawn_at_its_place_and_as_high_as_it_says() {
    let d = dxf("0\nTEXT\n8\nNAMES\n62\n1\n10\n10\n20\n20\n40\n5\n1\nAB\n");
    assert!(!d.shapes.is_empty());
    let (x0, y0, x1, y1) = bbox(&d);
    assert!(
        near(x0, 10.0) && near(y0, 20.0) && near(y1, 25.0),
        "{:?}",
        bbox(&d)
    );
    assert!(x1 > 10.0 + 5.0 && x1 < 10.0 + 15.0, "{x1}");
    assert!(d.shapes.iter().all(|s| s.layer == "NAMES" && !s.closed));
    assert!(d
        .shapes
        .iter()
        .all(|s| s.color.as_deref() == Some("#ff0000")));
    assert!(d.warnings.iter().any(|w| w.contains("stroke font")));
}

#[test]
fn the_width_factor_and_the_unit_of_the_file_scale_a_text() {
    let one = bbox(&dxf("0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n1\nABC\n"));
    let wide = bbox(&dxf("0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n41\n2\n1\nABC\n"));
    assert!(near(wide.2, one.2 * 2.0));
    assert!(near(wide.3, one.3));
    // inches: the same text is 25.4 times as big
    let inches = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n1\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n1\nABC\n0\nENDSEC\n0\nEOF\n";
    let big = read_dxf(inches.as_bytes(), &ReadOptions::default()).unwrap();
    assert!(near(bbox(&big).3, one.3 * 25.4));
}

#[test]
fn a_text_is_aligned_by_its_justification_and_a_turned_one_is_turned() {
    let left = bbox(&dxf("0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n1\nABC\n"));
    let width = left.2 - left.0;
    // centred on the alignment point (11, 21), which the file gives when the justification is not the left baseline
    let centre = bbox(&dxf(
        "0\nTEXT\n8\n0\n10\n0\n20\n0\n11\n50\n21\n0\n40\n5\n72\n1\n1\nABC\n",
    ));
    assert!(near(centre.0, 50.0 - width / 2.0) && near(centre.2, 50.0 + width / 2.0));
    let right = bbox(&dxf(
        "0\nTEXT\n8\n0\n10\n0\n20\n0\n11\n50\n21\n0\n40\n5\n72\n2\n1\nABC\n",
    ));
    assert!(near(right.2, 50.0));
    // the middle of the height and the top
    let middle = bbox(&dxf(
        "0\nTEXT\n8\n0\n10\n0\n20\n0\n11\n0\n21\n0\n40\n5\n72\n0\n73\n2\n1\nABC\n",
    ));
    assert!(near(middle.1, -2.5) && near(middle.3, 2.5));
    let top = bbox(&dxf(
        "0\nTEXT\n8\n0\n10\n0\n20\n0\n11\n0\n21\n0\n40\n5\n72\n0\n73\n3\n1\nABC\n",
    ));
    assert!(near(top.1, -5.0) && near(top.3, 0.0));
    // a quarter turn swaps the sides of the box
    let turned = bbox(&dxf("0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n50\n90\n1\nABC\n"));
    assert!(near(turned.0, -5.0) && near(turned.2, 0.0));
    assert!(near(turned.3, width));
}

#[test]
fn a_mirrored_text_is_drawn_on_the_other_side() {
    let plain = bbox(&dxf("0\nTEXT\n8\n0\n10\n10\n20\n0\n40\n5\n1\nAB\n"));
    let mirrored = bbox(&dxf(
        "0\nTEXT\n8\n0\n10\n10\n20\n0\n40\n5\n230\n-1\n1\nAB\n",
    ));
    assert!(near(mirrored.2, -plain.0) && near(mirrored.0, -plain.2));
}

#[test]
fn the_codes_of_a_drawing_program_are_turned_into_letters_and_the_unknown_ones_are_left_blank() {
    let a = dxf("0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n1\n5%%65\n");
    let b = dxf("0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n1\n5A\n");
    assert_eq!(a.shapes, b.shapes);
    let unicode = dxf("0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n1\n5\\U+0041\n");
    assert_eq!(unicode.shapes, b.shapes);
    // a character that is not in the font is blank and the letters keep their places
    let degree = dxf("0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n1\n5\\U+4E2DC\n");
    let spaced = dxf("0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n1\n5 C\n");
    assert_eq!(degree.shapes, spaced.shapes);
    assert!(degree.warnings.iter().any(|w| w.contains("left blank")));
    // underline and overline switches are dropped
    let under = dxf("0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n1\n%%uAB%%u\n");
    let plain = dxf("0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n1\nAB\n");
    assert_eq!(under.shapes, plain.shapes);
}

#[test]
fn an_mtext_loses_its_formatting_and_keeps_its_lines() {
    let d =
        dxf("0\nMTEXT\n8\n0\n10\n0\n20\n0\n40\n4\n71\n7\n3\n{\\fArial|b0;AB\n1\n\\Pcd}\\H2x;\n");
    let plain = dxf("0\nMTEXT\n8\n0\n10\n0\n20\n0\n40\n4\n71\n7\n1\nAB\\Pcd\n");
    assert_eq!(d.shapes, plain.shapes);
    // two rows of 4 mm with the gap of the font between them: the box is 2.5 rows high
    let (_, y0, _, y1) = bbox(&plain);
    assert!(near(y0, 0.0) && near(y1, 4.0 * 2.5), "{y0} {y1}");
}

#[test]
fn an_mtext_attachment_point_decides_where_the_box_hangs() {
    let top_left = bbox(&dxf("0\nMTEXT\n8\n0\n10\n0\n20\n0\n40\n4\n71\n1\n1\nAB\n"));
    let bottom_left = bbox(&dxf("0\nMTEXT\n8\n0\n10\n0\n20\n0\n40\n4\n71\n7\n1\nAB\n"));
    assert!(near(top_left.3, 0.0) && near(top_left.1, -4.0));
    assert!(near(bottom_left.1, 0.0) && near(bottom_left.3, 4.0));
    let bottom_right = bbox(&dxf("0\nMTEXT\n8\n0\n10\n0\n20\n0\n40\n4\n71\n9\n1\nAB\n"));
    assert!(near(bottom_right.2, 0.0));
    // the direction of the text turns it: along y
    let up = bbox(&dxf(
        "0\nMTEXT\n8\n0\n10\n0\n20\n0\n40\n4\n71\n7\n11\n0\n21\n1\n1\nAB\n",
    ));
    assert!(near(up.2, 0.0) && up.3 > 4.0);
}

#[test]
fn a_text_in_a_block_follows_the_insert() {
    let blocks = "0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n8\n0\n2\nTAG\n70\n0\n10\n0\n20\n0\n0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n1\nAB\n0\nENDBLK\n8\n0\n0\nENDSEC\n";
    let file = format!(
        "{blocks}0\nSECTION\n2\nENTITIES\n0\nINSERT\n8\nTOP\n2\nTAG\n10\n30\n20\n40\n41\n2\n42\n2\n0\nENDSEC\n0\nEOF\n"
    );
    let d = read_dxf(file.as_bytes(), &ReadOptions::default()).unwrap();
    let (x0, y0, _, y1) = bbox(&d);
    assert!(
        near(x0, 30.0) && near(y0, 40.0) && near(y1, 50.0),
        "{:?}",
        bbox(&d)
    );
    assert!(d.shapes.iter().all(|s| s.layer == "TOP"));
}

#[test]
fn a_dxf_text_that_cannot_be_drawn_is_skipped_with_a_note_and_the_rest_is_read() {
    let d = dxf(
        "0\nTEXT\n8\n0\n10\n0\n20\n0\n1\nNO HEIGHT\n0\nTEXT\n8\n0\n40\n5\n1\nNO PLACE\n0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n72\n9\n11\n9\n21\n9\n1\nUNKNOWN\n0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n1\n   \n0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n-5\n1\nNEGATIVE\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n1\n21\n1\n",
    );
    assert_eq!(d.shapes.len(), 1, "{:?}", d.warnings);
    assert!(d.warnings.iter().any(|w| w.contains("without a height")));
    assert!(d.warnings.iter().any(|w| w.contains("without its place")));
    assert!(d
        .warnings
        .iter()
        .any(|w| w.contains("justification that does not exist")));
    assert!(d.warnings.iter().any(|w| w.contains("cannot draw")));
}

#[test]
fn a_dxf_text_that_is_too_long_is_skipped() {
    let long = "A".repeat(DRAWING_MAX_CHARS + 1);
    let d = dxf(&format!("0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n1\n{long}\n"));
    assert!(d.shapes.is_empty());
    assert!(d.warnings.iter().any(|w| w.contains("characters")));
}

#[test]
fn the_height_of_a_svg_text_is_a_capital_of_seventy_two_hundredths_of_its_font_size() {
    let d = svg("<text x=\"10\" y=\"30\" font-size=\"10\" fill=\"#ff0000\">Hi</text>");
    assert!(!d.shapes.is_empty());
    let (x0, y0, x1, y1) = bbox(&d);
    // the baseline is y = 30 and the letters go up (smaller y in the drawing, which has y down)
    assert!(
        near(x0, 10.0) && near(y1, 30.0) && near(y0, 30.0 - 7.2),
        "{:?}",
        bbox(&d)
    );
    assert!(x1 > 10.0);
    assert!(d
        .shapes
        .iter()
        .all(|s| s.color.as_deref() == Some("#ff0000") && !s.closed));
    assert!(d.warnings.iter().any(|w| w.contains("stroke font")));
}

#[test]
fn the_anchor_of_a_svg_text_moves_it_and_a_transform_applies() {
    let start = bbox(&svg("<text x=\"50\" y=\"30\" font-size=\"10\">HH</text>"));
    let width = start.2 - start.0;
    let middle = bbox(&svg(
        "<text x=\"50\" y=\"30\" font-size=\"10\" text-anchor=\"middle\">HH</text>",
    ));
    assert!(near(middle.0, 50.0 - width / 2.0));
    let end = bbox(&svg(
        "<text x=\"50\" y=\"30\" font-size=\"10\" style=\"text-anchor:end\">HH</text>",
    ));
    assert!(near(end.2, 50.0));
    let moved = bbox(&svg(
        "<g transform=\"translate(5 -3)\"><text x=\"50\" y=\"30\" font-size=\"10\">HH</text></g>",
    ));
    assert!(near(moved.0, 55.0) && near(moved.3, 27.0));
}

#[test]
fn the_tags_inside_a_svg_text_are_dropped_and_the_entities_become_letters() {
    let nested = svg(
        "<text x=\"1\" y=\"20\" font-size=\"10\">A<tspan fill=\"red\">B</tspan>\n  C<!-- note --> &amp; <![CDATA[D]]></text>",
    );
    let flat = svg("<text x=\"1\" y=\"20\" font-size=\"10\">AB C &amp; D</text>");
    assert_eq!(nested.shapes, flat.shapes);
}

#[test]
fn a_svg_text_that_is_hidden_has_no_paint_or_is_empty_draws_nothing_and_the_rest_is_read() {
    let d = svg(
        "<text x=\"1\" y=\"20\" display=\"none\">A</text><text x=\"1\" y=\"20\" fill=\"none\">A</text><text x=\"1\" y=\"20\"/><text x=\"1\" y=\"20\">   </text><path d=\"M0 0 L5 0\" stroke=\"red\"/>",
    );
    assert_eq!(d.shapes.len(), 1, "{:?}", d.warnings);
}

#[test]
fn a_svg_text_with_a_letter_the_font_has_not_leaves_it_blank_and_says_so() {
    let d = svg("<text x=\"1\" y=\"20\" font-size=\"10\">A\u{4e2d}B</text>");
    let spaced = svg("<text x=\"1\" y=\"20\" font-size=\"10\">A B</text>");
    assert_eq!(d.shapes, spaced.shapes);
    assert!(d.warnings.iter().any(|w| w.contains("left blank")));
}

#[test]
fn a_svg_text_that_is_not_closed_is_an_error_and_never_a_panic() {
    let cut = "<svg width=\"10mm\" height=\"10mm\"><text x=\"1\" y=\"2\">AB";
    assert!(read_svg(cut.as_bytes(), &ReadOptions::default()).is_err());
    // a text that only an end tag of another name closes is left out whole
    let odd = "<svg><text x=\"1\" y=\"2\" fill=\"red\">AB</textPath></svg>";
    let d = read_svg(odd.as_bytes(), &ReadOptions::default()).unwrap();
    assert!(d.shapes.is_empty());
}

#[test]
fn the_text_of_a_drawing_is_laid_out_in_the_unit_it_was_given() {
    let a = for_drawing("AB", 10.0, 1.0, TextAlign::Left).unwrap();
    let b = for_drawing("AB", 0.5, 1.0, TextAlign::Left).unwrap();
    assert!(near(a.height, 10.0) && near(b.height, 0.5));
    assert!(near(a.width / 20.0, b.width));
    assert_eq!(a.blanked, 0);
    assert!(for_drawing("AB", 0.0, 1.0, TextAlign::Left).is_err());
    assert!(for_drawing("AB", f64::NAN, 1.0, TextAlign::Left).is_err());
    assert!(for_drawing("AB", 5.0, 0.0, TextAlign::Left).is_err());
    assert!(for_drawing("  ", 5.0, 1.0, TextAlign::Left).is_err());
    let one = for_drawing("\u{4e2d}A", 5.0, 1.0, TextAlign::Left).unwrap();
    assert_eq!(one.blanked, 1);
}

#[test]
fn a_fuzz_of_texts_with_a_fixed_seed_never_panics_and_never_gives_a_point_that_is_not_a_number() {
    let alphabet: Vec<char> = "AZ09 .%%\\\\{};PUSfH^#~+\n<>&é中".chars().collect();
    let mut seed = 0x9e37_79b9_u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..300 {
        let len = (next() % 40) as usize;
        let text: String = (0..len)
            .map(|_| alphabet[(next() % alphabet.len() as u64) as usize])
            .filter(|c| *c != '<' && *c != '&' && *c != '\n')
            .collect();
        let t = format!("0\nSECTION\n2\nENTITIES\n0\nMTEXT\n8\n0\n10\n1\n20\n2\n40\n3\n1\n{text}\n0\nTEXT\n8\n0\n10\n1\n20\n2\n40\n3\n1\n{text}\n0\nENDSEC\n0\nEOF\n");
        let d = read_dxf(t.as_bytes(), &ReadOptions::default()).unwrap();
        for s in &d.shapes {
            assert!(s.pts.iter().all(|p| p.0.is_finite() && p.1.is_finite()));
        }
        let s = format!("<svg><text x=\"1\" y=\"2\" fill=\"red\">{text}</text></svg>");
        let d = read_svg(s.as_bytes(), &ReadOptions::default()).unwrap();
        for s in &d.shapes {
            assert!(s.pts.iter().all(|p| p.0.is_finite() && p.1.is_finite()));
        }
    }
}

/// A `TEXT` with a justification from the point 10,10 to the point 50,10.
fn between(justification: u32) -> Drawing {
    dxf(&format!(
        "0\nTEXT\n8\n0\n10\n10\n20\n10\n40\n5\n72\n{justification}\n11\n50\n21\n10\n1\nAB\n"
    ))
}

#[test]
fn an_aligned_dxf_text_scales_to_the_line_between_its_points_and_a_fitted_one_keeps_its_height() {
    let plain = bbox(&dxf("0\nTEXT\n8\n0\n10\n10\n20\n10\n40\n5\n1\nAB\n"));
    let fitted = bbox(&between(5));
    assert!(
        near(fitted.0, 10.0) && near(fitted.2, 50.0) && near(fitted.3, 15.0),
        "{fitted:?}"
    );
    let aligned = bbox(&between(3));
    assert!(
        near(aligned.0, 10.0) && near(aligned.2, 50.0),
        "{aligned:?}"
    );
    assert!(near(aligned.3 - 10.0, 5.0 * 40.0 / (plain.2 - plain.0)));
    // the second point also turns the text
    let up = bbox(&dxf(
        "0\nTEXT\n8\n0\n10\n0\n20\n0\n40\n5\n72\n5\n11\n0\n21\n40\n1\nAB\n",
    ));
    assert!(
        near(up.1, 0.0) && near(up.3, 40.0) && near(up.0, -5.0),
        "{up:?}"
    );
}

#[test]
fn a_dxf_text_in_the_middle_is_centred_on_its_second_point() {
    let b = bbox(&between(4));
    assert!(near((b.0 + b.2) / 2.0, 50.0), "{b:?}");
    assert!(near((b.1 + b.3) / 2.0, 10.0), "{b:?}");
}

#[test]
fn an_aligned_dxf_text_with_no_length_is_skipped_with_a_note() {
    for second in ["11\n10\n21\n10\n", ""] {
        let d = dxf(&format!(
            "0\nTEXT\n8\n0\n10\n10\n20\n10\n40\n5\n72\n3\n{second}1\nAB\n"
        ));
        assert!(d.shapes.is_empty());
        assert!(d.warnings.iter().any(|w| w.contains("aligned or fitted")));
    }
}

/// A drawing with a block `B` that has the given entities, and the given entities of the drawing.
fn with_block(block: &str, entities: &str) -> Drawing {
    let text = format!(
        "0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nB\n10\n0\n20\n0\n{block}0\nENDBLK\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n"
    );
    read_dxf(text.as_bytes(), &ReadOptions::default()).unwrap()
}

#[test]
fn the_values_of_the_attributes_of_an_inserted_block_are_drawn() {
    let attrib = "0\nINSERT\n8\n0\n66\n1\n2\nB\n10\n100\n20\n100\n0\nATTRIB\n8\nTAGS\n10\n105\n20\n102\n40\n5\n1\nSN42\n2\nSERIAL\n70\n0\n0\nSEQEND\n";
    let d = with_block("", attrib);
    let text = dxf("0\nTEXT\n8\nTAGS\n10\n105\n20\n102\n40\n5\n1\nSN42\n");
    assert_eq!(d.shapes.len(), text.shapes.len(), "{:?}", d.warnings);
    assert_eq!(bbox(&d), bbox(&text));
    assert!(d.shapes.iter().all(|s| s.layer == "TAGS"));
    assert!(!d.warnings.iter().any(|w| w.contains("not supported")));
    // a hidden attribute is not drawn
    let hidden = with_block("", &attrib.replace("70\n0\n0\nSEQEND", "70\n1\n0\nSEQEND"));
    assert!(hidden.shapes.is_empty());
}

#[test]
fn a_constant_attribute_of_a_block_is_drawn_with_each_insert_and_a_template_is_not() {
    let insert = "0\nINSERT\n8\n0\n2\nB\n10\n10\n20\n0\n";
    let constant = "0\nATTDEF\n8\n0\n10\n0\n20\n0\n40\n5\n1\nREV\n2\nT\n70\n2\n";
    let d = with_block(constant, insert);
    assert!(!d.shapes.is_empty(), "{:?}", d.warnings);
    assert!(near(bbox(&d).0, 10.0));
    let template = with_block(&constant.replace("70\n2", "70\n0"), insert);
    assert!(template.shapes.is_empty());
    assert!(!template.warnings.iter().any(|w| w.contains("ATTDEF")));
}

#[test]
fn the_lines_of_a_svg_text_that_a_tspan_places_are_drawn_where_it_says() {
    let lines = svg("<text x=\"10\" y=\"20\" font-size=\"10\"><tspan x=\"10\" y=\"20\">AB</tspan>\n <tspan x=\"10\" y=\"35\">CD</tspan></text>");
    let apart = svg("<text x=\"10\" y=\"20\" font-size=\"10\">AB</text><text x=\"10\" y=\"35\" font-size=\"10\">CD</text>");
    let strokes = |d: &Drawing| d.shapes.iter().map(|s| s.pts.clone()).collect::<Vec<_>>();
    assert_eq!(strokes(&lines), strokes(&apart));
    // a line given as a step down from the one before, in the size of the text
    let stepped = svg(
        "<text x=\"10\" y=\"20\" font-size=\"10\">AB<tspan x=\"10\" dy=\"1.5em\">CD</tspan></text>",
    );
    assert_eq!(strokes(&stepped), strokes(&apart));
    // a step along goes on where the text before ended
    let along = svg("<text x=\"10\" y=\"20\" font-size=\"10\">A<tspan dx=\"5\">B</tspan></text>");
    let one = bbox(&svg("<text x=\"10\" y=\"20\" font-size=\"10\">A</text>"));
    let both = bbox(&along);
    assert!(both.2 > one.2 + 5.0, "{both:?}");
}

#[test]
fn a_tspan_with_nothing_in_it_or_cut_short_never_stops_the_reading() {
    for body in [
        "<text x=\"1\" y=\"20\"><tspan x=\"1\"></tspan></text>",
        "<text x=\"1\" y=\"20\"><tspan x=\"1\" y=\"nan\">A</tspan></text>",
        "<text x=\"1\" y=\"20\"><tspan dy=\"1e999em\">A</tspan></text>",
        "<text x=\"1\" y=\"20\"><!-- <tspan x=\"9\"> -->A</text>",
    ] {
        let d = svg(body);
        assert!(d
            .shapes
            .iter()
            .all(|s| s.pts.iter().all(|p| p.0.is_finite() && p.1.is_finite())));
    }
}
