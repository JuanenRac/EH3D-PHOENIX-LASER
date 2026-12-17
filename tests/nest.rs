// =============================================================================
// EH3D-PHOENIX-LASER - tests/nest.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! Nesting: the parts of a drawing laid on a sheet on drawings written here by hand. A part keeps everything that is inside its outline, nothing is copied, dropped or made smaller, no part
//! leaves the sheet less its margin, no two boxes are closer than the gap, and a layout that cannot be made is an error that changes nothing.

use eh3d_phoenix_laser::nest::{nest, NestSettings, Rotate, MAX_PARTS};
use eh3d_phoenix_laser::vector::{bounds_of, Drawing, Pt, Shape, Source};
use std::fs;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_phoenix-laser");

fn rect(id: &str, x: f64, y: f64, w: f64, h: f64) -> Shape {
    let mut s = Shape::new(
        "cut",
        Some("#ff0000"),
        vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)],
        true,
    );
    s.id = id.to_string();
    s
}

fn drawing(shapes: Vec<Shape>) -> Drawing {
    Drawing {
        source: Source::Dxf,
        shapes,
        warnings: Vec::new(),
        page_height_mm: None,
    }
}

fn sheet(w: f64, h: f64) -> NestSettings {
    NestSettings {
        sheet_w_mm: w,
        sheet_h_mm: h,
        gap_mm: 2.0,
        margin_mm: 3.0,
        rotate: Rotate::None,
    }
}

/// A plate with a hole in it (the hole is inside the plate and travels with it), a tall bar and a square, all of them far from where they will end up.
fn parts() -> Drawing {
    drawing(vec![
        rect("plate", 100.0, 100.0, 30.0, 20.0),
        rect("hole", 110.0, 105.0, 8.0, 5.0),
        rect("bar", 300.0, 0.0, 10.0, 40.0),
        rect("square", -50.0, -50.0, 25.0, 25.0),
    ])
}

fn box_of(d: &Drawing, ids: &[&str]) -> (Pt, Pt) {
    bounds_of(
        d.shapes
            .iter()
            .filter(|s| ids.contains(&s.id.as_str()))
            .flat_map(|s| s.pts.iter().copied()),
    )
    .unwrap()
}

#[test]
fn the_parts_are_laid_inside_the_sheet_with_the_gap_and_nothing_is_lost() {
    let d = parts();
    let s = sheet(100.0, 100.0);
    let made = nest(&d, &s).unwrap();
    // the hole is not a part: it belongs to the plate
    assert_eq!(made.parts, 3);
    assert_eq!(made.turned, 0);
    assert_eq!(made.drawing.shapes.len(), d.shapes.len());
    for (a, b) in d.shapes.iter().zip(&made.drawing.shapes) {
        assert_eq!(
            (&a.id, a.pts.len(), a.closed, &a.layer),
            (&b.id, b.pts.len(), b.closed, &b.layer)
        );
    }
    let (lo, hi) = made.drawing.bounds().unwrap();
    assert!(
        lo.0 >= 3.0 - 1e-9 && lo.1 >= 3.0 - 1e-9 && hi.0 <= 97.0 + 1e-9 && hi.1 <= 97.0 + 1e-9,
        "{lo:?} {hi:?}"
    );
    // the boxes of the parts are at least the gap apart
    let boxes = [
        box_of(&made.drawing, &["plate", "hole"]),
        box_of(&made.drawing, &["bar"]),
        box_of(&made.drawing, &["square"]),
    ];
    for (i, a) in boxes.iter().enumerate() {
        for b in &boxes[i + 1..] {
            let apart_x = a.1 .0 + 2.0 <= b.0 .0 + 1e-9 || b.1 .0 + 2.0 <= a.0 .0 + 1e-9;
            let apart_y = a.1 .1 + 2.0 <= b.0 .1 + 1e-9 || b.1 .1 + 2.0 <= a.0 .1 + 1e-9;
            assert!(apart_x || apart_y, "{a:?} {b:?}");
        }
    }
    assert!(made.fill > 0.0 && made.fill < 1.0);
    assert!(made.used_mm.0 <= 94.0 + 1e-9);
}

#[test]
fn what_is_inside_a_part_moves_with_it_and_keeps_its_place() {
    let made = nest(&parts(), &sheet(100.0, 100.0)).unwrap();
    let plate = box_of(&made.drawing, &["plate"]);
    let hole = box_of(&made.drawing, &["hole"]);
    // the hole was 10 mm to the right and 5 mm above the corner of the plate
    assert!((hole.0 .0 - plate.0 .0 - 10.0).abs() < 1e-9);
    assert!((hole.0 .1 - plate.0 .1 - 5.0).abs() < 1e-9);
    assert!(
        (plate.1 .0 - plate.0 .0 - 30.0).abs() < 1e-9
            && (plate.1 .1 - plate.0 .1 - 20.0).abs() < 1e-9
    );
}

#[test]
fn a_quarter_turn_lays_a_tall_part_along_the_row_and_is_a_true_turn() {
    let mut s = sheet(100.0, 100.0);
    s.rotate = Rotate::Quarter;
    let d = drawing(vec![
        // an L, tall: it must come out turned and not mirrored
        Shape::new(
            "cut",
            None,
            vec![
                (0.0, 0.0),
                (10.0, 0.0),
                (10.0, 5.0),
                (5.0, 5.0),
                (5.0, 40.0),
                (0.0, 40.0),
            ],
            true,
        ),
    ]);
    let made = nest(&d, &s).unwrap();
    assert_eq!((made.parts, made.turned), (1, 1));
    let (lo, hi) = made.drawing.bounds().unwrap();
    assert!((hi.0 - lo.0 - 40.0).abs() < 1e-9 && (hi.1 - lo.1 - 10.0).abs() < 1e-9);
    // the area, with its sign, is the same: a turn keeps it, a mirror image would change it
    let area = |p: &[Pt]| {
        (0..p.len())
            .map(|i| {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                a.0 * b.1 - b.0 * a.1
            })
            .sum::<f64>()
            / 2.0
    };
    assert!((area(&made.drawing.shapes[0].pts) - area(&d.shapes[0].pts)).abs() < 1e-9);
    // without the permission to turn, the same part stays as it is
    let kept = nest(&d, &sheet(100.0, 100.0)).unwrap();
    assert_eq!(kept.turned, 0);
    let (lo, hi) = kept.drawing.bounds().unwrap();
    assert!((hi.0 - lo.0 - 10.0).abs() < 1e-9 && (hi.1 - lo.1 - 40.0).abs() < 1e-9);
}

#[test]
fn a_part_that_does_not_fit_is_an_error_that_counts_it_and_nothing_is_laid_out() {
    let d = parts();
    // the bar is 40 mm: it does not fit a sheet of 30 mm without a turn
    let e = nest(&d, &sheet(30.0, 30.0)).unwrap_err();
    assert!(
        e.contains("do not fit") && e.contains("nothing was laid out"),
        "{e}"
    );
    let mut q = sheet(30.0, 45.0);
    q.rotate = Rotate::Quarter;
    assert!(nest(&d, &q).is_err());
    // two squares of 10 mm and a gap of 2 mm fit a row of 22 mm and not one of 21 mm side by side
    let two = drawing(vec![
        rect("a", 0.0, 0.0, 10.0, 10.0),
        rect("b", 50.0, 0.0, 10.0, 10.0),
    ]);
    let mut t = sheet(22.0, 10.0);
    t.margin_mm = 0.0;
    let made = nest(&two, &t).unwrap();
    assert_eq!(made.parts, 2);
    t.sheet_w_mm = 21.0;
    assert!(
        nest(&two, &t).is_err(),
        "no second row: the sheet is as high as one part"
    );
    t.sheet_h_mm = 22.0;
    assert_eq!(nest(&two, &t).unwrap().parts, 2);
}

#[test]
fn settings_that_cannot_be_used_and_drawings_that_cannot_be_laid_out_are_errors() {
    let d = parts();
    for bad in [
        NestSettings {
            sheet_w_mm: 0.0,
            ..sheet(100.0, 100.0)
        },
        NestSettings {
            sheet_h_mm: f64::NAN,
            ..sheet(100.0, 100.0)
        },
        NestSettings {
            sheet_w_mm: 20_000.0,
            ..sheet(100.0, 100.0)
        },
        NestSettings {
            gap_mm: -1.0,
            ..sheet(100.0, 100.0)
        },
        NestSettings {
            margin_mm: 60.0,
            ..sheet(100.0, 100.0)
        },
        NestSettings {
            gap_mm: f64::INFINITY,
            ..sheet(100.0, 100.0)
        },
    ] {
        assert!(nest(&d, &bad).is_err(), "{bad:?}");
    }
    assert!(nest(&drawing(Vec::new()), &sheet(100.0, 100.0)).is_err());
    let mut nan = parts();
    nan.shapes[0].pts[0].0 = f64::NAN;
    assert!(nest(&nan, &sheet(100.0, 100.0)).is_err());
    let many: Vec<Shape> = (0..MAX_PARTS + 1)
        .map(|i| rect(&format!("p{i}"), i as f64 * 20.0, 0.0, 1.0, 1.0))
        .collect();
    assert!(nest(&drawing(many), &sheet(100.0, 100.0)).is_err());
}

#[test]
fn the_same_drawing_gives_the_same_layout_every_time() {
    let s = sheet(100.0, 100.0);
    let a = nest(&parts(), &s).unwrap();
    let b = nest(&parts(), &s).unwrap();
    assert_eq!(a.drawing, b.drawing);
    // random rectangles from a fixed seed: whatever fits is inside the sheet with the gap, and what does not is an error
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % 1000) as f64 / 1000.0
    };
    for round in 0..40 {
        let n = 1 + (next() * 14.0) as usize;
        // the parts start apart, so that none holds another and each is a part of its own
        let shapes: Vec<Shape> = (0..n)
            .map(|i| {
                let (x, y) = (
                    (i % 5) as f64 * 60.0 + next() * 20.0,
                    (i / 5) as f64 * 60.0 + next() * 20.0,
                );
                rect(
                    &format!("r{round}_{i}"),
                    x,
                    y,
                    3.0 + next() * 30.0,
                    3.0 + next() * 30.0,
                )
            })
            .collect();
        let mut s = sheet(150.0, 150.0);
        s.rotate = if round % 2 == 0 {
            Rotate::Quarter
        } else {
            Rotate::None
        };
        s.gap_mm = next() * 5.0;
        if let Ok(made) = nest(&drawing(shapes.clone()), &s) {
            let (lo, hi) = made.drawing.bounds().unwrap();
            assert!(
                lo.0 >= s.margin_mm - 1e-6 && lo.1 >= s.margin_mm - 1e-6,
                "{round}"
            );
            assert!(
                hi.0 <= 150.0 - s.margin_mm + 1e-6 && hi.1 <= 150.0 - s.margin_mm + 1e-6,
                "{round}"
            );
            assert_eq!(made.parts, n);
            // a part keeps its size, whatever way it was turned
            for (a, b) in shapes.iter().zip(&made.drawing.shapes) {
                let (alo, ahi) = bounds_of(a.pts.iter().copied()).unwrap();
                let (blo, bhi) = bounds_of(b.pts.iter().copied()).unwrap();
                let (aw, ah) = (ahi.0 - alo.0, ahi.1 - alo.1);
                let (bw, bh) = (bhi.0 - blo.0, bhi.1 - blo.1);
                let same = (aw - bw).abs() < 1e-6 && (ah - bh).abs() < 1e-6;
                let turned = (aw - bh).abs() < 1e-6 && (ah - bw).abs() < 1e-6;
                assert!(same || (turned && s.rotate == Rotate::Quarter), "{round}");
            }
        }
    }
}

#[test]
fn the_command_writes_a_laid_out_drawing_and_never_over_the_one_it_reads() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("nest_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let input = dir.join("parts.svg");
    fs::write(
        &input,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"400mm\" height=\"300mm\" viewBox=\"0 0 400 300\"><rect id=\"a\" x=\"200\" y=\"100\" width=\"30\" height=\"20\" stroke=\"#ff0000\" fill=\"none\"/><rect id=\"b\" x=\"300\" y=\"10\" width=\"10\" height=\"40\" stroke=\"#ff0000\" fill=\"none\"/></svg>",
    )
    .unwrap();
    let out = dir.join("nested.svg");
    let run = |extra: &[&str]| {
        Command::new(BIN)
            .arg("nest")
            .arg(&input)
            .arg(&out)
            .args(extra)
            .output()
            .unwrap()
    };
    let r = run(&[
        "--sheet", "100,100", "--gap", "2", "--margin", "3", "--rotate", "quarter",
    ]);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let text = fs::read_to_string(&out).unwrap();
    assert!(text.contains("<svg"));
    assert!(String::from_utf8_lossy(&r.stdout).contains("2 parts"));
    // no sheet: nothing is written
    let _ = fs::remove_file(&out);
    let r = run(&[]);
    assert!(!r.status.success());
    assert!(!out.exists());
    // a part that does not fit
    let r = run(&["--sheet", "20,20"]);
    assert!(!r.status.success() && !out.exists());
    assert!(String::from_utf8_lossy(&r.stderr).contains("do not fit"));
    // never over the drawing that is read
    let r = Command::new(BIN)
        .arg("nest")
        .arg(&input)
        .arg(&input)
        .args(["--sheet", "100,100"])
        .output()
        .unwrap();
    assert!(!r.status.success());
    assert!(fs::read_to_string(&input).unwrap().contains("id=\"a\""));
}

/// An L with a notch (a box of 40 x 40 mm whose notch is free) and a small square, far from where they will end up.
fn l_and_square() -> Drawing {
    let mut l = Shape::new(
        "cut",
        Some("#ff0000"),
        vec![
            (100.0, 100.0),
            (140.0, 100.0),
            (140.0, 110.0),
            (110.0, 110.0),
            (110.0, 140.0),
            (100.0, 140.0),
        ],
        true,
    );
    l.id = "ell".to_string();
    drawing(vec![l, rect("small", 500.0, 500.0, 8.0, 8.0)])
}

#[test]
fn by_shape_a_small_part_goes_into_the_notch_of_a_part_that_the_boxes_cannot_share() {
    use eh3d_phoenix_laser::nest::{nest_by_shape, verify_shapes};
    let d = l_and_square();
    let s = sheet(52.0, 52.0);
    // by boxes the two parts do not fit a sheet of 52 mm
    assert!(nest(&d, &s).unwrap_err().contains("do not fit"));
    let made = nest_by_shape(&d, &s).unwrap();
    assert_eq!((made.parts, made.turned), (2, 0));
    assert_eq!(made.drawing.shapes.len(), d.shapes.len());
    // nothing is lost, copied or made smaller: every stroke keeps its points' count and its size
    for (a, b) in d.shapes.iter().zip(&made.drawing.shapes) {
        assert_eq!(
            (&a.id, a.pts.len(), a.closed),
            (&b.id, b.pts.len(), b.closed)
        );
        let (la, ha) = bounds_of(a.pts.iter().copied()).unwrap();
        let (lb, hb) = bounds_of(b.pts.iter().copied()).unwrap();
        assert!(((ha.0 - la.0) - (hb.0 - lb.0)).abs() < 1e-9);
        assert!(((ha.1 - la.1) - (hb.1 - lb.1)).abs() < 1e-9);
    }
    // the square lies in the notch, and the check of the layout passes on it
    let (lo, hi) = box_of(&made.drawing, &["small"]);
    let (ll, lh) = box_of(&made.drawing, &["ell"]);
    assert!(lo.0 > ll.0 + 10.0 && lo.1 > ll.1 + 10.0 && hi.0 < lh.0 && hi.1 < lh.1);
    verify_shapes(&made.drawing, &[0, 1], &s).unwrap();
    // the same drawing gives the same layout
    let again = nest_by_shape(&d, &s).unwrap();
    assert_eq!(made.drawing.shapes[1].pts, again.drawing.shapes[1].pts);
}

#[test]
fn by_shape_the_gap_the_sheet_and_the_turns_are_kept_and_what_cannot_be_laid_is_an_error() {
    use eh3d_phoenix_laser::nest::{nest_by_shape, MAX_SHAPE_PARTS};
    let s = sheet(52.0, 52.0);
    // a gap that the notch cannot give leaves the square out: nothing is laid
    let tight = NestSettings { gap_mm: 30.0, ..s };
    assert!(nest_by_shape(&l_and_square(), &tight)
        .unwrap_err()
        .contains("do not fit"));
    // a quarter turn lays a tall bar on a sheet that is wide and low
    let bar = drawing(vec![rect("bar", 0.0, 0.0, 5.0, 40.0)]);
    let low = sheet(60.0, 20.0);
    assert!(nest_by_shape(&bar, &low).is_err());
    let turned = nest_by_shape(
        &bar,
        &NestSettings {
            rotate: Rotate::Quarter,
            ..low
        },
    )
    .unwrap();
    assert_eq!(turned.turned, 1);
    let (lo, hi) = box_of(&turned.drawing, &["bar"]);
    assert!(((hi.0 - lo.0) - 40.0).abs() < 1e-9 && ((hi.1 - lo.1) - 5.0).abs() < 1e-9);
    // a drawing with nothing, with a point that is not a number and with too many parts is an error
    assert!(nest_by_shape(&drawing(Vec::new()), &s).is_err());
    let mut nan = rect("n", 0.0, 0.0, 5.0, 5.0);
    nan.pts[0].0 = f64::NAN;
    assert!(nest_by_shape(&drawing(vec![nan]), &s).is_err());
    let many: Vec<Shape> = (0..=MAX_SHAPE_PARTS)
        .map(|i| rect(&format!("p{i}"), (i * 10) as f64, 0.0, 5.0, 5.0))
        .collect();
    assert!(nest_by_shape(&drawing(many), &sheet(10_000.0, 100.0))
        .unwrap_err()
        .contains("nesting by shape takes at most"));
}

#[test]
fn the_command_lays_out_by_shape_and_refuses_another_word() {
    let dir = std::env::temp_dir().join(format!("phoenix_nest_shape_{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let input = dir.join("in.svg");
    let out = dir.join("out.svg");
    fs::write(
        &input,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100mm\" height=\"100mm\" viewBox=\"0 0 100 100\">\
         <path id=\"ell\" d=\"M10 10 L50 10 L50 20 L20 20 L20 50 L10 50 Z\" stroke=\"#ff0000\" fill=\"none\"/>\
         <rect id=\"small\" x=\"70\" y=\"70\" width=\"8\" height=\"8\" stroke=\"#ff0000\" fill=\"none\"/></svg>",
    )
    .unwrap();
    let run = |by: &str| {
        Command::new(BIN)
            .arg("nest")
            .arg(&input)
            .arg(&out)
            .args([
                "--sheet", "52,52", "--gap", "2", "--margin", "3", "--by", by,
            ])
            .output()
            .unwrap()
    };
    let r = run("shape");
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    assert!(String::from_utf8_lossy(&r.stdout).contains("2 parts"));
    assert!(String::from_utf8_lossy(&r.stderr).contains("outlines"));
    // by boxes the same sheet is too small
    let _ = fs::remove_file(&out);
    let r = run("box");
    assert!(!r.status.success() && !out.exists());
    let r = run("circle");
    assert!(!r.status.success());
    assert!(String::from_utf8_lossy(&r.stderr).contains("box or shape"));
    let _ = fs::remove_dir_all(&dir);
}
