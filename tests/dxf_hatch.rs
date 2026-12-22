// =============================================================================
// EH3D-PHOENIX-LASER - tests/dxf_hatch.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The hatches and the solids of a DXF drawing, written here as text (nothing is a copy of a drawing made by somebody else): the outline of a hatch with a polyline path or with a path of
//! edges, the order of the corners of a solid, a hatch in a block, damaged hatches and a fuzz with a fixed seed.

use eh3d_phoenix_laser::dxf::read_dxf;
use eh3d_phoenix_laser::vector::{Drawing, ReadOptions};

fn doc(entities: &str) -> String {
    format!("0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n")
}

fn read(entities: &str) -> Drawing {
    read_dxf(doc(entities).as_bytes(), &ReadOptions::default()).unwrap()
}

/// A hatch whose only path is a polyline path of a square of 10 mm.
const POLY_HATCH: &str = "0\nHATCH\n8\nFILL\n10\n0\n20\n0\n30\n0\n210\n0\n220\n0\n230\n1\n2\nSOLID\n70\n1\n71\n0\n91\n1\n92\n7\n72\n0\n73\n1\n93\n4\n10\n0\n20\n0\n10\n10\n20\n0\n10\n10\n20\n10\n10\n0\n20\n10\n97\n0\n75\n0\n76\n1\n98\n0\n";

/// A hatch whose path is made of four edges (three lines and a half circle), as a drawing program writes a rounded slot.
const EDGE_HATCH: &str = "0\nHATCH\n8\n0\n91\n1\n92\n1\n93\n4\n72\n1\n10\n0\n20\n0\n11\n20\n21\n0\n72\n2\n10\n20\n20\n5\n40\n5\n50\n270\n51\n90\n73\n1\n72\n1\n10\n20\n20\n10\n11\n0\n21\n10\n72\n1\n10\n0\n20\n10\n11\n0\n21\n0\n97\n0\n75\n0\n";

#[test]
fn the_outline_of_a_hatch_with_a_polyline_path_is_drawn_and_its_fill_is_not() {
    let d = read(POLY_HATCH);
    assert_eq!(d.shapes.len(), 1);
    let s = &d.shapes[0];
    assert!(s.closed);
    assert_eq!(s.layer, "FILL");
    assert_eq!(s.pts.len(), 4);
    assert_eq!(s.pts[2], (10.0, 10.0));
    assert!(d.warnings.iter().any(|w| w.contains("fill pattern is not")));
}

#[test]
fn a_hatch_with_edges_chains_its_lines_and_arcs_into_one_closed_outline() {
    let d = read(EDGE_HATCH);
    assert_eq!(d.shapes.len(), 1, "{:?}", d.warnings);
    let s = &d.shapes[0];
    assert!(s.closed);
    // the half circle goes from the bottom of the right end (20, 0) to its top (20, 10) round the right side: it reaches x = 25 at most and stays at the right of x = 20
    let (x0, x1) = s
        .pts
        .iter()
        .fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    assert!(
        (x0 - 0.0).abs() < 1e-9 && (x1 - 25.0).abs() < 0.05,
        "{x0} {x1}"
    );
    assert!(s
        .pts
        .iter()
        .filter(|p| p.0 > 20.5)
        .all(|p| p.1 > -0.001 && p.1 < 10.001));
    assert!(s.pts.iter().filter(|p| p.0 > 20.5).count() >= 4);
    // the last point does not repeat the first
    assert!(s.pts.first() != s.pts.last());
}

#[test]
fn an_arc_edge_that_turns_clockwise_goes_the_other_way_round() {
    let ccw = "0\nHATCH\n8\n0\n91\n1\n92\n1\n93\n3\n72\n2\n10\n0\n20\n0\n40\n5\n50\n0\n51\n180\n73\n1\n72\n1\n10\n-5\n20\n0\n11\n5\n21\n0\n72\n1\n10\n5\n20\n0\n11\n5\n21\n0\n97\n0\n";
    let cw = ccw.replace("51\n180\n73\n1", "51\n180\n73\n0");
    let a = read(ccw);
    let b = read(&cw);
    let top = |d: &Drawing| d.shapes[0].pts.iter().any(|p| p.1 > 4.9);
    let bottom = |d: &Drawing| d.shapes[0].pts.iter().any(|p| p.1 < -4.9);
    assert!(top(&a) && !bottom(&a));
    assert!(bottom(&b) && !top(&b));
}

#[test]
fn a_hatch_with_several_paths_gives_one_shape_for_each() {
    let two = "0\nHATCH\n8\n0\n91\n2\n92\n7\n72\n0\n73\n1\n93\n3\n10\n0\n20\n0\n10\n10\n20\n0\n10\n0\n20\n10\n92\n23\n72\n0\n73\n1\n93\n3\n10\n2\n20\n2\n10\n4\n20\n2\n10\n2\n20\n4\n97\n0\n";
    let d = read(two);
    assert_eq!(d.shapes.len(), 2);
    assert!(d.warnings.iter().any(|w| w.contains("2 path(s)")));
}

#[test]
fn a_hatch_that_has_nothing_to_draw_or_only_splines_says_so() {
    let d = read("0\nHATCH\n8\n0\n91\n0\n");
    assert!(d.shapes.is_empty());
    assert!(d.warnings.iter().any(|w| w.starts_with("HATCH")));
    let spline = "0\nHATCH\n8\n0\n91\n1\n92\n1\n93\n1\n72\n4\n94\n3\n97\n0\n";
    let d = read(spline);
    assert!(d.shapes.is_empty());
    assert!(d.warnings.iter().any(|w| w.contains("splines")));
}

#[test]
fn a_solid_takes_its_corners_in_the_order_of_the_file_and_a_triangle_has_three() {
    // the file gives the corners 1, 2, 4, 3: the outline goes round the square
    let square = "0\nSOLID\n8\n0\n10\n0\n20\n0\n11\n10\n21\n0\n12\n0\n22\n10\n13\n10\n23\n10\n";
    let d = read(square);
    assert_eq!(d.shapes.len(), 1);
    assert_eq!(
        d.shapes[0].pts,
        vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]
    );
    assert!(d.shapes[0].closed);
    // the fourth corner equal to the third is a triangle, and a missing one is too
    let tri = "0\nSOLID\n8\n0\n10\n0\n20\n0\n11\n10\n21\n0\n12\n0\n22\n10\n13\n0\n23\n10\n";
    assert_eq!(read(tri).shapes[0].pts.len(), 3);
    let tri = "0\nTRACE\n8\n0\n10\n0\n20\n0\n11\n10\n21\n0\n12\n0\n22\n10\n";
    assert_eq!(read(tri).shapes[0].pts.len(), 3);
    // two corners are not a solid
    let d = read("0\nSOLID\n8\n0\n10\n0\n20\n0\n11\n10\n21\n0\n");
    assert!(d.shapes.is_empty());
    assert!(d.warnings.iter().any(|w| w.starts_with("a SOLID")));
}

#[test]
fn a_hatch_in_a_block_is_drawn_where_the_insert_puts_it() {
    let blocks = format!(
        "0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nB\n10\n0\n20\n0\n{POLY_HATCH}0\nENDBLK\n0\nENDSEC\n"
    );
    let text = format!(
        "{blocks}{}",
        doc("0\nINSERT\n8\nPLACED\n2\nB\n10\n100\n20\n50\n41\n2\n42\n2\n")
    );
    let d = read_dxf(text.as_bytes(), &ReadOptions::default()).unwrap();
    assert_eq!(d.shapes.len(), 1);
    let s = &d.shapes[0];
    assert_eq!(s.layer, "FILL");
    assert_eq!(s.pts[0], (100.0, 50.0));
    assert_eq!(s.pts[2], (120.0, 70.0));
}

/// A small generator of numbers (xorshift64): the same sequence on every machine.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

#[test]
fn damaged_hatches_never_panic_with_a_fixed_seed() {
    let mut rng = Rng(0x5eed_1a5e_0000_0039);
    for source in [POLY_HATCH, EDGE_HATCH] {
        let lines: Vec<&str> = source.lines().collect();
        for _ in 0..400 {
            let mut l: Vec<String> = lines.iter().map(|s| (*s).to_string()).collect();
            for _ in 0..1 + rng.below(4) {
                if l.is_empty() {
                    break;
                }
                let i = rng.below(l.len());
                match rng.below(4) {
                    0 => l[i] = ["", "x", "-1", "1e999", "nan", "99999999999"][rng.below(6)].into(),
                    1 => {
                        l.remove(i);
                    }
                    2 => l.insert(i, (rng.next() % 100).to_string()),
                    _ => l.truncate(i.max(1)),
                }
            }
            let text = doc(&format!("{}\n", l.join("\n")));
            // either a drawing or a refusal; the only thing that must not happen is a panic, and no shape may hold a point that is not a number
            if let Ok(d) = read_dxf(text.as_bytes(), &ReadOptions::default()) {
                assert!(d
                    .shapes
                    .iter()
                    .all(|s| s.pts.iter().all(|p| p.0.is_finite() && p.1.is_finite())));
            }
        }
    }
}

// ---------------------------------------------------------------- the lines of the fill pattern (`[read] dxf_hatch_fill`)

const SQUARE_PATH: &str =
    "92\n7\n72\n0\n73\n1\n93\n4\n10\n0\n20\n0\n10\n10\n20\n0\n10\n10\n20\n10\n10\n0\n20\n10\n";
const HOLE_PATH: &str =
    "92\n23\n72\n0\n73\n1\n93\n4\n10\n4\n20\n4\n10\n6\n20\n4\n10\n6\n20\n6\n10\n4\n20\n6\n";

/// A hatch of the paths given (`n` of them), solid or not, whose pattern is the text given (from the style `75` on).
fn pattern_hatch(solid: u8, n: u8, paths: &str, pattern: &str) -> String {
    format!(
        "0\nHATCH\n8\nFILL\n10\n0\n20\n0\n30\n0\n210\n0\n220\n0\n230\n1\n2\nANSI31\n70\n{solid}\n71\n0\n91\n{n}\n{paths}97\n0\n{pattern}98\n0\n"
    )
}

fn read_filled(entities: &str) -> Drawing {
    let opts = ReadOptions {
        dxf_hatch_fill: true,
        ..ReadOptions::default()
    };
    read_dxf(doc(entities).as_bytes(), &opts).unwrap()
}

fn strokes(d: &Drawing) -> Vec<&eh3d_phoenix_laser::vector::Shape> {
    d.shapes.iter().filter(|s| !s.closed).collect()
}

/// A pattern of continuous lines at `angle` degrees that pass through (`bx`, `by`) and are `spacing` apart.
fn plain_lines(angle: f64, bx: f64, by: f64, spacing: f64) -> String {
    format!("75\n0\n76\n1\n52\n0\n41\n1\n77\n0\n78\n1\n53\n{angle}\n43\n{bx}\n44\n{by}\n45\n0\n46\n{spacing}\n79\n0\n")
}

#[test]
fn the_lines_of_a_pattern_fill_the_outline_only_when_the_setting_is_on() {
    let text = pattern_hatch(0, 1, SQUARE_PATH, &plain_lines(0.0, 0.0, 1.0, 2.0));
    // off by default: only the outline, and the note says that the fill is not drawn
    let off = read(&text);
    assert_eq!(off.shapes.len(), 1);
    assert!(off
        .warnings
        .iter()
        .any(|w| w.contains("fill pattern is not")));
    let on = read_filled(&text);
    let lines = strokes(&on);
    assert_eq!(on.shapes.len(), 1 + 5, "{:?}", on.warnings);
    assert_eq!(lines.len(), 5);
    // lines at y = 1, 3, 5, 7 and 9 from the left side to the right side
    let mut ys: Vec<f64> = lines.iter().map(|s| s.pts[0].1).collect();
    ys.sort_by(f64::total_cmp);
    assert_eq!(ys, [1.0, 3.0, 5.0, 7.0, 9.0]);
    for s in &lines {
        assert_eq!(s.layer, "FILL");
        assert!(
            (s.pts[0].0 - 0.0).abs() < 1e-9 && (s.pts[1].0 - 10.0).abs() < 1e-9,
            "{:?}",
            s.pts
        );
        assert!((s.pts[0].1 - s.pts[1].1).abs() < 1e-9);
    }
    assert!(
        on.warnings
            .iter()
            .any(|w| w.contains("5 line(s) of its fill pattern")),
        "{:?}",
        on.warnings
    );
}

#[test]
fn a_turned_pattern_dashes_a_hole_a_scale_and_a_user_defined_spacing_are_followed() {
    // lines at 90 degrees through x = 1: vertical lines at x = 1, 3, 5, 7 and 9
    let vertical = read_filled(&pattern_hatch(
        0,
        1,
        SQUARE_PATH,
        &plain_lines(90.0, 1.0, 0.0, 2.0),
    ));
    let mut xs: Vec<f64> = strokes(&vertical).iter().map(|s| s.pts[0].0).collect();
    xs.sort_by(f64::total_cmp);
    assert_eq!(xs, [1.0, 3.0, 5.0, 7.0, 9.0]);
    // dashes of 3 mm and gaps of 1 mm: three dashes on each of the five lines, the last one cut at the outline
    let dashed = "75\n0\n76\n1\n52\n0\n41\n1\n77\n0\n78\n1\n53\n0\n43\n0\n44\n1\n45\n0\n46\n2\n79\n2\n49\n3\n49\n-1\n";
    let d = read_filled(&pattern_hatch(0, 1, SQUARE_PATH, dashed));
    let dashes = strokes(&d);
    assert_eq!(dashes.len(), 15, "{:?}", d.warnings);
    let length = |s: &&eh3d_phoenix_laser::vector::Shape| (s.pts[1].0 - s.pts[0].0).abs();
    assert_eq!(
        dashes
            .iter()
            .filter(|s| (length(s) - 3.0).abs() < 1e-9)
            .count(),
        10
    );
    assert_eq!(
        dashes
            .iter()
            .filter(|s| (length(s) - 2.0).abs() < 1e-9)
            .count(),
        5
    );
    // a hole: the line through the middle is cut in two
    let hole = pattern_hatch(
        0,
        2,
        &format!("{SQUARE_PATH}{HOLE_PATH}"),
        &plain_lines(0.0, 0.0, 1.0, 2.0),
    );
    let d = read_filled(&hole);
    assert_eq!(strokes(&d).len(), 6, "{:?}", d.warnings);
    let middle: Vec<_> = strokes(&d)
        .into_iter()
        .filter(|s| (s.pts[0].1 - 5.0).abs() < 1e-9)
        .collect();
    assert_eq!(middle.len(), 2);
    // the scale of the pattern multiplies the base and the spacing: the same five lines
    let scaled =
        "75\n0\n76\n1\n52\n0\n41\n2\n77\n0\n78\n1\n53\n0\n43\n0\n44\n0.5\n45\n0\n46\n1\n79\n0\n";
    assert_eq!(
        strokes(&read_filled(&pattern_hatch(0, 1, SQUARE_PATH, scaled))).len(),
        5
    );
    // a user-defined pattern has an angle and a spacing and no lines of definition: 45 degrees and 3 mm
    let user = "75\n0\n76\n0\n52\n45\n41\n3\n77\n0\n";
    let d = read_filled(&pattern_hatch(0, 1, SQUARE_PATH, user));
    assert_eq!(strokes(&d).len(), 5, "{:?}", d.warnings);
    // a rotation of the whole pattern turns its lines
    let turned =
        "75\n0\n76\n1\n52\n90\n41\n1\n77\n0\n78\n1\n53\n0\n43\n0\n44\n0\n45\n0\n46\n2\n79\n0\n";
    let d = read_filled(&pattern_hatch(0, 1, SQUARE_PATH, turned));
    assert!(
        strokes(&d)
            .iter()
            .all(|s| (s.pts[0].0 - s.pts[1].0).abs() < 1e-9),
        "{:?}",
        d.warnings
    );
}

#[test]
fn a_solid_fill_a_spacing_too_close_and_a_pattern_with_no_lines_draw_no_line_and_say_so() {
    // a solid fill: the flag 70 is 1
    let d = read_filled(&pattern_hatch(
        1,
        1,
        SQUARE_PATH,
        &plain_lines(0.0, 0.0, 1.0, 2.0),
    ));
    assert_eq!(d.shapes.len(), 1);
    assert!(
        d.warnings.iter().any(|w| w.contains("solid fill")),
        "{:?}",
        d.warnings
    );
    // lines closer than 0.05 mm
    let d = read_filled(&pattern_hatch(
        0,
        1,
        SQUARE_PATH,
        &plain_lines(0.0, 0.0, 1.0, 0.01),
    ));
    assert_eq!(d.shapes.len(), 1);
    assert!(
        d.warnings
            .iter()
            .any(|w| w.contains("closer to its neighbours")),
        "{:?}",
        d.warnings
    );
    // a pattern with no line
    let d = read_filled(&pattern_hatch(
        0,
        1,
        SQUARE_PATH,
        "75\n0\n76\n1\n52\n0\n41\n1\n77\n0\n78\n0\n",
    ));
    assert_eq!(d.shapes.len(), 1);
    // a dense pattern (0.06 mm) still draws every line, one for each 0.06 mm of the 10 mm of the square
    let d = read_filled(&pattern_hatch(
        0,
        1,
        SQUARE_PATH,
        &plain_lines(0.0, 0.0, 0.0, 0.06),
    ));
    assert!(
        (150..=170).contains(&strokes(&d).len()),
        "{}",
        strokes(&d).len()
    );
    // the limit of shapes of the reader still holds over the lines
    let opts = ReadOptions {
        dxf_hatch_fill: true,
        limits: eh3d_phoenix_laser::vector::Limits {
            max_shapes: 3,
            ..eh3d_phoenix_laser::vector::Limits::default()
        },
        ..ReadOptions::default()
    };
    let text = doc(&pattern_hatch(
        0,
        1,
        SQUARE_PATH,
        &plain_lines(0.0, 0.0, 1.0, 2.0),
    ));
    assert!(read_dxf(text.as_bytes(), &opts).is_err());
}

#[test]
fn damaged_patterns_are_read_or_refused_and_never_stop_the_program() {
    let mut rng = Rng(0x5eed_1a5e_0000_0077);
    let source = pattern_hatch(0, 1, SQUARE_PATH, "75\n0\n76\n1\n52\n0\n41\n1\n77\n0\n78\n1\n53\n30\n43\n0\n44\n0\n45\n1\n46\n2\n79\n2\n49\n3\n49\n-1\n");
    let lines: Vec<&str> = source.lines().collect();
    let opts = ReadOptions {
        dxf_hatch_fill: true,
        ..ReadOptions::default()
    };
    for _ in 0..400 {
        let mut l: Vec<String> = lines.iter().map(|s| (*s).to_string()).collect();
        for _ in 0..1 + rng.below(4) {
            if l.is_empty() {
                break;
            }
            let i = rng.below(l.len());
            match rng.below(4) {
                0 => {
                    l[i] = ["", "x", "-1", "1e999", "nan", "0", "99999999999", "1e-9"][rng.below(8)]
                        .into()
                }
                1 => {
                    l.remove(i);
                }
                2 => l.insert(i, (rng.next() % 100).to_string()),
                _ => l.truncate(i.max(1)),
            }
        }
        let text = doc(&format!("{}\n", l.join("\n")));
        if let Ok(d) = read_dxf(text.as_bytes(), &opts) {
            assert!(d
                .shapes
                .iter()
                .all(|s| s.pts.iter().all(|p| p.0.is_finite() && p.1.is_finite())));
        }
    }
}

#[test]
fn an_ellipse_edge_of_a_hatch_is_drawn_as_the_half_ellipse_it_is() {
    // a half ellipse 40 wide and 10 high over its diameter
    let hatch = "0\nHATCH\n8\n0\n91\n1\n92\n1\n93\n2\n72\n3\n10\n0\n20\n0\n11\n20\n21\n0\n40\n0.5\n50\n0\n51\n180\n73\n1\n72\n1\n10\n-20\n20\n0\n11\n20\n21\n0\n97\n0\n";
    let d = read(hatch);
    assert_eq!(d.shapes.len(), 1, "{:?}", d.warnings);
    let pts = &d.shapes[0].pts;
    let top = pts.iter().fold(f64::MIN, |m, p| m.max(p.1));
    assert!((top - 10.0).abs() < 0.05, "{top}");
    assert!(pts.iter().all(|p| p.1 > -1e-9 && p.0.abs() < 20.0 + 1e-9));
    assert!(!d.warnings.iter().any(|w| w.contains("cannot be read")));
    // clockwise it is the lower half
    let down = read(&hatch.replace("51\n180\n73\n1", "51\n180\n73\n0"));
    let low = down.shapes[0].pts.iter().fold(f64::MAX, |m, p| m.min(p.1));
    assert!((low + 10.0).abs() < 0.05, "{low}");
}

#[test]
fn a_spline_edge_of_a_hatch_is_drawn_from_its_knots_and_control_points() {
    // a parabola from 0,0 over 10,20 to 20,0 (its top is at 10) closed by a line
    let hatch = "0\nHATCH\n8\n0\n91\n1\n92\n1\n93\n2\n72\n4\n94\n2\n73\n0\n74\n0\n95\n6\n96\n3\n40\n0\n40\n0\n40\n0\n40\n1\n40\n1\n40\n1\n10\n0\n20\n0\n10\n10\n20\n20\n10\n20\n20\n0\n72\n1\n10\n20\n20\n0\n11\n0\n21\n0\n97\n0\n";
    let d = read(hatch);
    assert_eq!(d.shapes.len(), 1, "{:?}", d.warnings);
    let pts = &d.shapes[0].pts;
    let top = pts.iter().fold(f64::MIN, |m, p| m.max(p.1));
    assert!((top - 10.0).abs() < 0.05, "{top}");
    assert!(d.shapes[0].closed);
    // knots that do not fit the control points are not guessed
    let bad = read(&hatch.replace("96\n3\n40\n0\n", "96\n3\n"));
    assert!(bad.warnings.iter().any(|w| w.contains("cannot be read")));
}
