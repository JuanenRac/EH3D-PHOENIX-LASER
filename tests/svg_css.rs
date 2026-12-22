// =============================================================================
// EH3D-PHOENIX-LASER - tests/svg_css.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The rules of the `style` element of an SVG (the way a drawing program writes its colours as classes): a tag, a class or an id, alone or joined, in a list with commas; the order in which
//! a rule, a presentation attribute and the `style` attribute win; what is skipped with a note; and a random check with a fixed seed. Every drawing is written here as text.

use eh3d_phoenix_laser::svg::read_svg;
use eh3d_phoenix_laser::vector::{Drawing, ReadOptions};

fn svg(body: &str) -> Drawing {
    let text = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100mm\" height=\"50mm\" viewBox=\"0 0 100 50\">{body}</svg>"
    );
    read_svg(text.as_bytes(), &ReadOptions::default()).unwrap()
}

fn colors(d: &Drawing) -> Vec<String> {
    d.shapes
        .iter()
        .map(|s| s.color.clone().unwrap_or_default())
        .collect()
}

const LINE: &str = "d=\"M0 0 L10 0\"";

#[test]
fn a_class_gives_its_stroke_and_its_fill() {
    let d = svg(&format!(
        "<style>.a {{ fill: none; stroke: #ff0000 }}</style><path class=\"a\" {LINE}/><path {LINE}/>"
    ));
    // the second path has no class: black fill, which is its colour
    assert_eq!(colors(&d), ["#ff0000", "#000000"]);
}

#[test]
fn a_style_in_defs_with_a_cdata_section_is_read_as_a_drawing_program_writes_it() {
    let d = svg(&format!(
        "<defs><style><![CDATA[\n.cls-1,.cls-2{{fill:none;stroke:#0000ff;stroke-miterlimit:10;}}\n.cls-2{{stroke:#00ff00;}}\n]]></style></defs><g><path class=\"cls-1\" {LINE}/><path class=\"cls-2\" {LINE}/></g>"
    ));
    assert_eq!(colors(&d), ["#0000ff", "#00ff00"]);
}

#[test]
fn a_rule_of_a_tag_an_id_and_a_mix_of_them_matches() {
    let d = svg(&format!(
        "<style>path {{ fill: none; stroke: red }} #b {{ stroke: blue }} path.c {{ stroke: lime }} line.c {{ stroke: yellow }}</style><path {LINE}/><path id=\"b\" {LINE}/><path class=\"c\" {LINE}/>"
    ));
    assert_eq!(colors(&d), ["#ff0000", "#0000ff", "#00ff00"]);
}

#[test]
fn a_rule_of_more_weight_wins_and_among_equals_the_last_one_of_the_file() {
    let d = svg(&format!(
        "<style>.a {{ fill: none; stroke: red }} path {{ stroke: green }} #x {{ stroke: blue }} .b {{ fill: none; stroke: red }} .b {{ stroke: lime }}</style><path class=\"a\" {LINE}/><path class=\"a\" id=\"x\" {LINE}/><path class=\"b\" {LINE}/>"
    ));
    assert_eq!(colors(&d), ["#ff0000", "#0000ff", "#00ff00"]);
}

#[test]
fn a_rule_beats_an_attribute_and_the_style_attribute_beats_a_rule() {
    let by_rule = svg(&format!(
        "<style>.a {{ stroke: red }}</style><path class=\"a\" fill=\"none\" stroke=\"lime\" {LINE}/>"
    ));
    assert_eq!(colors(&by_rule), ["#ff0000"]);
    let by_style = svg(&format!(
        "<style>.a {{ stroke: red }}</style><path class=\"a\" fill=\"none\" stroke=\"lime\" style=\"stroke:#0000ff\" {LINE}/>"
    ));
    assert_eq!(colors(&by_style), ["#0000ff"]);
}

#[test]
fn a_class_on_a_group_reaches_what_is_inside_it() {
    let d = svg(&format!(
        "<style>.g {{ fill: none; stroke: red }}</style><g class=\"g\"><path {LINE}/><g><path {LINE}/></g></g>"
    ));
    assert_eq!(colors(&d), ["#ff0000", "#ff0000"]);
}

#[test]
fn a_rule_can_hide_an_element_and_can_colour_a_text() {
    let d = svg(&format!(
        "<style>.h {{ display: none }} .t {{ fill: #00ff00 }}</style><path class=\"h\" stroke=\"red\" {LINE}/><text class=\"t\" x=\"1\" y=\"20\" font-size=\"10\">A</text>"
    ));
    assert!(!d.shapes.is_empty());
    assert!(d
        .shapes
        .iter()
        .all(|s| s.color.as_deref() == Some("#00ff00")));
}

#[test]
fn an_element_before_the_style_is_not_touched_by_it() {
    let d = svg(&format!(
        "<path stroke=\"blue\" fill=\"none\" class=\"a\" {LINE}/><style>.a {{ stroke: red }}</style><path stroke=\"blue\" fill=\"none\" class=\"a\" {LINE}/>"
    ));
    assert_eq!(colors(&d), ["#0000ff", "#ff0000"]);
}

#[test]
fn comments_capitals_important_and_other_properties_are_taken_out() {
    let d = svg(&format!(
        "<style>/* a comment {{ stroke: lime }} */ .a {{ STROKE : red !important ; stroke-width: 3; fill: none }}</style><path class=\"a\" {LINE}/>"
    ));
    assert_eq!(colors(&d), ["#ff0000"]);
}

#[test]
fn a_selector_that_is_not_a_tag_a_class_or_an_id_is_skipped_with_a_note() {
    for selector in [
        "path:hover",
        "> path",
        ".a >",
        "path[d]",
        "path + path",
        ".",
        "#",
    ] {
        let d = svg(&format!(
            "<style>{selector} {{ fill: none; stroke: red }}</style><path class=\"a\" {LINE}/>"
        ));
        assert_eq!(colors(&d), ["#000000"], "{selector}");
        assert!(
            d.warnings.iter().any(|w| w.contains("selector")),
            "{selector}: {:?}",
            d.warnings
        );
    }
    // a list keeps the selectors it can read
    let d = svg(&format!(
        "<style>.a + path, .a {{ fill: none; stroke: red }}</style><path class=\"a\" {LINE}/>"
    ));
    assert_eq!(colors(&d), ["#ff0000"]);
    assert!(d.warnings.iter().any(|w| w.contains("selector")));
}

#[test]
fn an_at_rule_is_skipped_whole_and_the_rules_after_it_are_read() {
    let d = svg(&format!(
        "<style>@media print {{ .a {{ stroke: lime }} }} @font-face {{ font-family: x }} .a {{ fill: none; stroke: red }}</style><path class=\"a\" {LINE}/>"
    ));
    assert_eq!(colors(&d), ["#ff0000"]);
    assert!(d.warnings.iter().any(|w| w.contains("@ rule")));
}

#[test]
fn a_style_with_too_many_rules_keeps_the_first_ones_and_says_so() {
    let mut css = String::from(".a { fill: none; stroke: red }");
    for i in 0..2100 {
        css.push_str(&format!(".c{i} {{ fill: none }}"));
    }
    let d = svg(&format!("<style>{css}</style><path class=\"a\" {LINE}/>"));
    assert_eq!(colors(&d), ["#ff0000"]);
    assert!(d.warnings.iter().any(|w| w.contains("more rules")));
}

#[test]
fn a_style_that_is_cut_or_empty_never_stops_the_reading() {
    for css in [
        "",
        "{",
        "}",
        ".a {",
        ".a { stroke",
        "{}{}",
        ".a { stroke: }",
        "/* never closed",
    ] {
        let d = svg(&format!(
            "<style>{css}</style><path stroke=\"red\" {LINE}/>"
        ));
        assert_eq!(d.shapes.len(), 1, "{css:?}");
    }
}

#[test]
fn a_fuzz_of_styles_with_a_fixed_seed_never_panics() {
    let alphabet: Vec<char> = "{}.#;:@/* ,!ab-1fillstroke red>[]()".chars().collect();
    let mut seed = 0x1234_5678_9abc_def1_u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..400 {
        let len = (next() % 80) as usize;
        let css: String = (0..len)
            .map(|_| alphabet[(next() % alphabet.len() as u64) as usize])
            .collect();
        let text = format!(
            "<svg width=\"10mm\" height=\"10mm\"><style>{css}</style><path class=\"a b\" id=\"x\" d=\"M0 0 L5 0\" stroke=\"red\"/></svg>"
        );
        let d = read_svg(text.as_bytes(), &ReadOptions::default()).unwrap();
        for s in &d.shapes {
            assert!(s.pts.iter().all(|p| p.0.is_finite() && p.1.is_finite()));
        }
    }
}

#[test]
fn a_selector_can_ask_for_what_the_element_is_inside_of() {
    let color = |selector: &str, body: &str| {
        let d = svg(&format!(
            "<style>{selector} {{ fill: none; stroke: red }}</style>{body}"
        ));
        assert!(
            !d.warnings.iter().any(|w| w.contains("selector")),
            "{selector}: {:?}",
            d.warnings
        );
        colors(&d)[0] == "#ff0000"
    };
    let deep = format!("<g class=\"a\"><g id=\"b\"><path {LINE}/></g></g>");
    let near = format!("<g class=\"a\"><path {LINE}/></g>");
    let out = format!("<g class=\"z\"><path {LINE}/></g>");
    for body in [&deep, &near] {
        assert!(color(".a path", body));
        assert!(color("g path", body));
    }
    assert!(!color(".a path", &out));
    assert!(color(".a > path", &near));
    assert!(!color(".a > path", &deep));
    assert!(color(".a>#b>path", &deep));
    assert!(color(".a g path", &deep));
    assert!(!color("#b .a path", &deep));
}

#[test]
fn a_longer_selector_weighs_more_than_a_shorter_one() {
    let d = svg(&format!(
        "<style>.a path {{ fill: none; stroke: red }} path {{ stroke: blue }}</style><g class=\"a\"><path {LINE}/></g>"
    ));
    assert_eq!(colors(&d), ["#ff0000"]);
}

#[test]
fn current_color_takes_the_color_of_the_element_that_is_drawn() {
    let body = format!("<g color=\"red\" stroke=\"currentColor\"><path {LINE}/><path color=\"blue\" {LINE}/></g><path style=\"color: #0f0; stroke: currentColor\" {LINE}/><path stroke=\"currentColor\" {LINE}/>");
    assert_eq!(
        colors(&svg(&body)),
        ["#ff0000", "#0000ff", "#00ff00", "#000000"]
    );
    // a rule of a style gives the color too
    let ruled = svg(&format!(
        "<style>.a {{ color: red }}</style><path class=\"a\" fill=\"currentColor\" {LINE}/>"
    ));
    assert_eq!(colors(&ruled), ["#ff0000"]);
}

#[test]
fn the_size_and_the_anchor_of_a_group_reach_the_texts_inside() {
    let text = |body: &str| svg(body).shapes;
    let own = text("<text x=\"50\" y=\"30\" font-size=\"8\" text-anchor=\"middle\">AB</text>");
    let grouped = text("<g font-size=\"8\" style=\"text-anchor: middle\"><g><text x=\"50\" y=\"30\">AB</text></g></g>");
    let ruled = text("<style>.t { font-size: 8px; text-anchor: middle }</style><g class=\"t\"><text x=\"50\" y=\"30\">AB</text></g>");
    assert!(!own.is_empty());
    assert_eq!(own, grouped);
    assert_eq!(own, ruled);
    // the element still wins over its group
    let inner = text("<g font-size=\"20\" text-anchor=\"end\"><text x=\"50\" y=\"30\" font-size=\"8\" text-anchor=\"middle\">AB</text></g>");
    assert_eq!(own, inner);
}
