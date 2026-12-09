// =============================================================================
// EH3D-PHOENIX-LASER - tests/object_identity.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The identity of the objects of a drawing: what the readers of SVG, DXF and LBRN2 give each shape (the `id` of an element, the handle of an entity, the place of a shape of a project),
//! that it is the same every time the same file is read, that two objects never share one, and the `objects` command that lists them. Every file here is written by hand.

use eh3d_phoenix_laser::dxf::read_dxf;
use eh3d_phoenix_laser::lbrn2::read_lbrn2;
use eh3d_phoenix_laser::objects::list;
use eh3d_phoenix_laser::svg::read_svg;
use eh3d_phoenix_laser::vconfig::Settings;
use eh3d_phoenix_laser::vector::{
    clean_id, is_valid_id, Collector, Drawing, Limits, ReadOptions, Source, MAX_ID_CHARS,
};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");

fn svg(body: &str) -> Drawing {
    let text = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:inkscape=\"http://www.inkscape.org/namespaces/inkscape\" width=\"100mm\" height=\"100mm\" viewBox=\"0 0 100 100\">{body}</svg>"
    );
    read_svg(text.as_bytes(), &ReadOptions::default()).unwrap()
}

fn ids(d: &Drawing) -> Vec<(String, u32)> {
    d.shapes.iter().map(|s| (s.id.clone(), s.part)).collect()
}

fn dxf(entities: &str) -> Drawing {
    let text = format!("0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n");
    read_dxf(text.as_bytes(), &ReadOptions::default()).unwrap()
}

const RECT_A: &str = "<rect id=\"logo\" x=\"1\" y=\"1\" width=\"10\" height=\"10\" fill=\"none\" stroke=\"#ff0000\"/>";
const CIRCLE_B: &str =
    "<circle id=\"hole\" cx=\"30\" cy=\"30\" r=\"4\" fill=\"none\" stroke=\"#ff0000\"/>";
const PATH_C: &str = "<path d=\"M 50 50 L 60 50 L 60 60 Z\" fill=\"none\" stroke=\"#00ff00\"/>";

#[test]
fn an_svg_element_is_named_by_its_id_and_one_without_is_named_by_its_place() {
    let d = svg(&format!("{RECT_A}{CIRCLE_B}{PATH_C}"));
    assert_eq!(
        ids(&d),
        vec![
            ("logo".to_string(), 0),
            ("hole".to_string(), 0),
            ("s3".to_string(), 0)
        ]
    );
    // the same file read again gives the same identities
    assert_eq!(ids(&d), ids(&svg(&format!("{RECT_A}{CIRCLE_B}{PATH_C}"))));
}

#[test]
fn an_object_with_several_strokes_keeps_one_identity_and_numbers_its_parts() {
    let two = "<path id=\"two\" d=\"M 0 0 L 5 0 L 5 5 Z M 20 20 L 30 20 L 30 30 Z\" fill=\"none\" stroke=\"#ff0000\"/>";
    let d = svg(&format!("{two}{RECT_A}"));
    assert_eq!(
        ids(&d),
        vec![
            ("two".to_string(), 0),
            ("two".to_string(), 1),
            ("logo".to_string(), 0)
        ]
    );
    let objects = list(&d, &Settings::default());
    assert_eq!(objects.len(), 2);
    assert_eq!((objects[0].id.as_str(), objects[0].strokes), ("two", 2));
    assert_eq!((objects[1].id.as_str(), objects[1].strokes), ("logo", 1));
}

#[test]
fn two_elements_with_the_same_id_get_two_identities_in_the_order_they_are_read() {
    let a = "<rect id=\"x\" x=\"0\" y=\"0\" width=\"5\" height=\"5\" fill=\"none\" stroke=\"#ff0000\"/>";
    let d = svg(&format!("{a}{a}{a}"));
    let found: Vec<String> = d.shapes.iter().map(|s| s.id.clone()).collect();
    assert_eq!(found, ["x", "x~2", "x~3"]);
}

#[test]
fn many_elements_with_the_same_id_are_named_in_a_time_that_grows_with_their_number() {
    let a = "<path id=\"a\" d=\"M 0 0 L 1 0\" fill=\"none\" stroke=\"#ff0000\"/>";
    // a `~` of the file is cleaned to `_`, so a suffix that is given can never be one the file already has
    let body = format!(
        "<path id=\"a~3\" d=\"M 0 0 L 1 0\" fill=\"none\" stroke=\"#ff0000\"/>{}",
        a.repeat(20_000)
    );
    let started = std::time::Instant::now();
    let d = svg(&body);
    // each repeated identity used to try every number from 2 again, a time that grew with the square of their number
    assert!(
        started.elapsed() < std::time::Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
    let found: Vec<&str> = d.shapes.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(found.len(), 20_001);
    assert_eq!(&found[..5], ["a_3", "a", "a~2", "a~3", "a~4"]);
    let unique: std::collections::HashSet<&str> = found.iter().copied().collect();
    assert_eq!(unique.len(), found.len());
}

#[test]
fn an_id_with_characters_that_cannot_be_typed_is_cleaned_and_a_long_one_is_cut() {
    let odd = "<rect id=\"a b/c;d\" x=\"0\" y=\"0\" width=\"5\" height=\"5\" fill=\"none\" stroke=\"#ff0000\"/>";
    let d = svg(odd);
    assert_eq!(d.shapes[0].id, "a_b_c_d");
    let long = format!(
        "<rect id=\"{}\" x=\"0\" y=\"0\" width=\"5\" height=\"5\" fill=\"none\" stroke=\"#ff0000\"/>",
        "n".repeat(MAX_ID_CHARS + 30)
    );
    let d = svg(&long);
    assert_eq!(d.shapes[0].id.chars().count(), MAX_ID_CHARS);
    assert_eq!(clean_id("   "), None);
    assert_eq!(clean_id(""), None);
    assert!(is_valid_id("a.b-c_d~2"));
    assert!(!is_valid_id(""));
    assert!(!is_valid_id("a b"));
    assert!(!is_valid_id("a,b"));
    assert!(!is_valid_id("a=b"));
    assert!(!is_valid_id(&"x".repeat(MAX_ID_CHARS + 7)));
}

#[test]
fn the_label_of_an_element_is_its_name_and_without_one_the_id_is() {
    let labelled = "<rect id=\"r1\" inkscape:label=\"Front panel\" x=\"0\" y=\"0\" width=\"5\" height=\"5\" fill=\"none\" stroke=\"#ff0000\"/>";
    let d = svg(&format!("{labelled}{CIRCLE_B}{PATH_C}"));
    assert_eq!(d.shapes[0].name.as_deref(), Some("Front panel"));
    assert_eq!(d.shapes[1].name.as_deref(), Some("hole"));
    assert_eq!(d.shapes[2].name, None);
}

#[test]
fn a_dxf_entity_is_named_by_its_handle_and_an_insert_owns_the_strokes_of_its_block() {
    let d = dxf(
        "0\nLINE\n5\n1F\n8\nA\n10\n0\n20\n0\n11\n10\n21\n0\n0\nLINE\n8\nA\n10\n0\n20\n5\n11\n10\n21\n5\n0\nLINE\n5\n2a\n8\nB\n10\n0\n20\n9\n11\n10\n21\n9\n",
    );
    let found: Vec<String> = d.shapes.iter().map(|s| s.id.clone()).collect();
    // the second line has no handle: it is named by its place
    assert_eq!(found, ["h1F", "e2", "h2a"]);
    let blocks = "0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nB\n10\n0\n20\n0\n0\nLINE\n5\n9\n8\n0\n10\n0\n20\n0\n11\n5\n21\n0\n0\nLINE\n5\nA\n8\n0\n10\n0\n20\n1\n11\n5\n21\n1\n0\nENDBLK\n0\nENDSEC\n";
    let text = format!(
        "{blocks}0\nSECTION\n2\nENTITIES\n0\nINSERT\n5\n100\n8\nL\n2\nB\n10\n0\n20\n0\n0\nINSERT\n5\n101\n8\nL\n2\nB\n10\n20\n20\n0\n0\nENDSEC\n0\nEOF\n"
    );
    let d = read_dxf(text.as_bytes(), &ReadOptions::default()).unwrap();
    assert_eq!(
        ids(&d),
        vec![
            ("h100".to_string(), 0),
            ("h100".to_string(), 1),
            ("h101".to_string(), 0),
            ("h101".to_string(), 1)
        ]
    );
}

#[test]
fn a_polyline_of_the_old_form_is_one_object() {
    let d = dxf(
        "0\nPOLYLINE\n5\nC0\n8\nA\n66\n1\n70\n0\n0\nVERTEX\n5\nC1\n8\nA\n10\n0\n20\n0\n0\nVERTEX\n5\nC2\n8\nA\n10\n10\n20\n0\n0\nVERTEX\n5\nC3\n8\nA\n10\n10\n20\n10\n0\nSEQEND\n5\nC4\n8\nA\n0\nLINE\n5\nD0\n8\nA\n10\n0\n20\n0\n11\n3\n21\n3\n",
    );
    assert_eq!(
        ids(&d),
        vec![("hC0".to_string(), 0), ("hD0".to_string(), 0)]
    );
}

fn lbrn2(shapes: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<LightBurnProject AppVersion=\"9.9.00\" FormatVersion=\"1\">\n{shapes}</LightBurnProject>\n"
    )
}

fn rect(w: f64) -> String {
    format!("<Shape Type=\"Rect\" CutIndex=\"0\" W=\"{w}\" H=\"5\" Cr=\"0\"><XForm>1 0 0 1 0 0</XForm></Shape>\n")
}

#[test]
fn the_shapes_of_a_project_are_named_by_their_place_and_a_group_is_not_an_object() {
    let group = format!(
        "<Shape Type=\"Group\" CutIndex=\"0\"><XForm>1 0 0 1 20 0</XForm><Children>{}{}</Children></Shape>\n",
        rect(2.0),
        rect(3.0)
    );
    let text = lbrn2(&format!("{}{group}{}", rect(1.0), rect(4.0)));
    let d = read_lbrn2(text.as_bytes(), &ReadOptions::default()).unwrap();
    let found: Vec<String> = d.shapes.iter().map(|s| s.id.clone()).collect();
    assert_eq!(found, ["o1", "o2", "o3", "o4"]);
    let again = read_lbrn2(text.as_bytes(), &ReadOptions::default()).unwrap();
    assert_eq!(ids(&d), ids(&again));
}

#[test]
fn a_reader_that_does_not_say_where_its_objects_begin_gives_each_stroke_its_own() {
    let mut c = Collector::new(Source::Svg, Limits::default());
    c.push("a", None, vec![(0.0, 0.0), (1.0, 0.0)], false)
        .unwrap();
    c.push("a", None, vec![(0.0, 1.0), (1.0, 1.0)], false)
        .unwrap();
    let d = c.finish();
    assert_eq!(d.shapes[0].id, "s1");
    assert_eq!(d.shapes[1].id, "s2");
    // a stroke that is dropped does not use up an identity of its own: the next one is named by its place in the objects begun
    let mut c = Collector::new(Source::Svg, Limits::default());
    c.begin_object("s", Some("keep"), Some("A name"));
    c.push("a", None, vec![(0.0, 0.0), (0.0, 0.0)], false)
        .unwrap();
    c.push("a", None, vec![(0.0, 0.0), (2.0, 0.0)], false)
        .unwrap();
    let d = c.finish();
    assert_eq!(d.shapes.len(), 1);
    assert_eq!((d.shapes[0].id.as_str(), d.shapes[0].part), ("keep", 0));
    assert_eq!(d.shapes[0].name.as_deref(), Some("A name"));
}

/// A small generator with a fixed seed.
struct Lcg(u64);

impl Lcg {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

#[test]
fn random_drawings_give_stable_identities_that_no_two_objects_share() {
    let mut rng = Lcg(0x005E_ED1D);
    let names = ["a", "b", "a b", "x/y", "A", "a", "", "q.1", "q_1"];
    for round in 0..40 {
        let mut body = String::new();
        for k in 0..(2 + rng.below(8)) {
            let name = names[rng.below(names.len() as u64) as usize];
            let id = if name.is_empty() {
                String::new()
            } else {
                format!(" id=\"{name}\"")
            };
            let x = rng.below(80);
            if rng.below(2) == 0 {
                body.push_str(&format!(
                    "<rect{id} x=\"{x}\" y=\"{k}\" width=\"5\" height=\"5\" fill=\"none\" stroke=\"#ff0000\"/>"
                ));
            } else {
                body.push_str(&format!(
                    "<path{id} d=\"M {x} 0 L {x} 9 L 9 9 Z M 40 40 L 50 40 L 50 50 Z\" fill=\"none\" stroke=\"#ff0000\"/>"
                ));
            }
        }
        let d = svg(&body);
        let again = svg(&body);
        assert_eq!(ids(&d), ids(&again), "round {round}");
        let mut seen: Vec<String> = Vec::new();
        for s in &d.shapes {
            assert!(is_valid_id(&s.id), "round {round}: '{}'", s.id);
            if s.part == 0 {
                assert!(!seen.contains(&s.id), "round {round}: {} twice", s.id);
                seen.push(s.id.clone());
            } else {
                assert!(seen.contains(&s.id), "round {round}");
            }
        }
    }
}

#[test]
fn the_objects_command_lists_the_objects_with_their_identity_and_name() {
    let dir = std::env::temp_dir().join(format!("eh3d-laser-objects-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("drawing.svg");
    let text = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:inkscape=\"http://www.inkscape.org/namespaces/inkscape\" width=\"100mm\" height=\"100mm\" viewBox=\"0 0 100 100\"><rect id=\"r1\" inkscape:label=\"Front panel\" x=\"0\" y=\"0\" width=\"10\" height=\"10\" fill=\"none\" stroke=\"#ff0000\"/>{CIRCLE_B}</svg>"
    );
    std::fs::write(&file, text).unwrap();
    let out = Command::new(BIN)
        .args(["objects", &file.to_string_lossy()])
        .output()
        .expect("the program starts");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.status.success(), "{stdout}");
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 2, "{stdout}");
    assert!(lines[0].starts_with("r1: 1 stroke(s) (1 closed), 40.0 mm, layer #ff0000"));
    assert!(lines[0].ends_with("named Front panel"), "{}", lines[0]);
    assert!(lines[1].starts_with("hole: "), "{}", lines[1]);
    assert!(!lines[1].contains("named"), "{}", lines[1]);
}
