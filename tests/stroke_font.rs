// =============================================================================
// EH3D-PHOENIX-LASER - tests/stroke_font.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The characters of the font of strokes: every one that the program says it has is drawn inside its box of 4 by 6, and no two look the same.

use eh3d_phoenix_laser::text::{has_glyph, layout, Layout};
use eh3d_phoenix_laser::vconfig::TextSettings;

/// One character, 6 mm high: a unit of the lattice is 1 mm.
fn one(c: char) -> Layout {
    let t = TextSettings {
        height_mm: 6.0,
        ..TextSettings::default()
    };
    layout(&c.to_string(), &t).unwrap_or_else(|e| panic!("{c}: {e}"))
}

fn inside_the_box(c: char) {
    let l = one(c);
    assert!(!l.strokes.is_empty(), "{c} has no strokes");
    for stroke in &l.strokes {
        assert!(stroke.len() >= 2, "{c} has a stroke of one point");
        for &(x, y) in stroke {
            assert!((-1e-9..=4.0 + 1e-9).contains(&x), "{c}: x {x}");
            assert!((-1e-9..=6.0 + 1e-9).contains(&y), "{c}: y {y}");
        }
    }
}

#[test]
fn the_signs_of_labels_are_drawn_inside_the_box_of_a_letter() {
    let signs = "\"#$%&*;<>@[]\\|\u{b0}\u{b1}\u{b5}\u{20ac}";
    for c in signs.chars() {
        assert!(has_glyph(c), "{c}");
        inside_the_box(c);
    }
    let drawn: Vec<_> = signs.chars().map(|c| one(c).strokes).collect();
    for (i, a) in drawn.iter().enumerate() {
        for b in &drawn[i + 1..] {
            assert_ne!(a, b);
        }
    }
}

#[test]
fn a_character_outside_the_font_is_still_refused_by_name() {
    let refused = layout("A\u{4e2d}", &TextSettings::default()).unwrap_err();
    assert!(refused.contains("not in the font") && refused.contains('\u{4e2d}'));
}

#[test]
fn the_accented_letters_of_the_latin_languages_are_drawn_and_keep_the_height_of_the_line() {
    let letters = "ÀÁÂÃÄÅÇÈÉÊËÌÍÎÏÑÒÓÔÕÖØÙÚÛÜÝß¡¿";
    let mut drawn = Vec::new();
    for c in letters.chars() {
        assert!(has_glyph(c), "{c}");
        inside_the_box(c);
        drawn.push(one(c).strokes);
    }
    for (i, a) in drawn.iter().enumerate() {
        for b in &drawn[i + 1..] {
            assert_ne!(a, b);
        }
    }
    // lower case is burnt as its capital, accents included
    for (low, up) in "àáâãäåçèéêëìíîïñòóôõöøùúûüý"
        .chars()
        .zip("ÀÁÂÃÄÅÇÈÉÊËÌÍÎÏÑÒÓÔÕÖØÙÚÛÜÝ".chars())
    {
        assert_eq!(one(low), one(up), "{low}");
    }
    // the mark is over the letter, and the cedilla under it
    let top = |c: char| {
        one(c)
            .strokes
            .iter()
            .flatten()
            .fold(0.0f64, |m, p| m.max(p.1))
    };
    assert!((top('É') - 6.0).abs() < 1e-9 && (top('Ç') - 6.0).abs() < 1e-9);
    assert!(one('Ç').strokes.iter().flatten().any(|p| p.1 < 1e-9));
    assert_eq!(
        layout("CAÑÓN", &TextSettings::default()).unwrap().height_mm,
        layout("CANON", &TextSettings::default()).unwrap().height_mm
    );
}
