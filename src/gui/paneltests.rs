// =============================================================================
// EH3D-PHOENIX-LASER - src/gui/paneltests.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The panels and the windows of the program drawn with no screen: in every language and at narrow and wide sizes no word is cut at the sides, no two widgets share an identity, the whole
//! frame draws in every view with every panel in front, and the buttons of the newer panels do what they say when they are pressed with the pointer.

use super::ribbon::{Tool, View};
use super::*;
use crate::macros::Macro;
use crate::wincamera::{word, words};

const DRAWING: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40mm\" height=\"20mm\" viewBox=\"0 0 40 20\"><rect id=\"a\" x=\"1\" y=\"1\" width=\"10\" height=\"10\" stroke=\"#ff0000\" fill=\"none\"/><rect id=\"b\" x=\"20\" y=\"1\" width=\"10\" height=\"10\" stroke=\"#0000ff\" fill=\"none\"/></svg>";

const PANELS: [(&str, PanelDraw); 12] = [
    ("cut_settings", App::panel_cut_settings),
    ("properties", App::panel_properties),
    ("library", App::panel_library),
    ("materials", App::panel_materials),
    ("jog", App::panel_jog),
    ("machine", App::panel_machine),
    ("camera", App::panel_camera),
    ("simulation", App::panel_simulation),
    ("job", App::panel_job),
    ("report", App::panel_report),
    ("console", App::panel_console),
    ("attachments", App::panel_attachments),
];

const MODES: [Mode; 11] = [
    Mode::Engrave,
    Mode::Calibrate,
    Mode::Cut,
    Mode::Focus,
    Mode::Frame,
    Mode::Preview,
    Mode::Trace,
    Mode::Text,
    Mode::Qr,
    Mode::Marks,
    Mode::Barcode,
];

/// A window with a drawing of two layers that was worked out, a library of materials, a macro, a report and an extra pass, so that the panels have something to show.
fn full_app(lang: Lang, tag: &str) -> App {
    let dir = std::env::temp_dir().join(format!(
        "eh3d-laser-panels-{tag}-{}-{}",
        lang.code(),
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let drawing = dir.join("two.svg");
    std::fs::write(&drawing, DRAWING).unwrap();
    let mut app = App::build(lang, None, false);
    assert!(app.win.open_dropped(&drawing));
    app.win.set_layer_field(0, LayerField::Power, "30".into());
    app.win.set_layer_field(0, LayerField::Speed, "600".into());
    app.win.set_layer_field(1, LayerField::Power, "40".into());
    app.win.set_layer_field(1, LayerField::Speed, "900".into());
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/materials.cfg");
    assert!(app.win.run_job(Job::OpenMaterials, &library));
    app.win.macro_list = vec![Macro {
        name: "park".into(),
        lines: vec!["G0 X0 Y0".into()],
    }];
    assert!(app.win.compute(), "{:?}", app.win.status);
    app.win.make_report();
    app.win.shop.new_label = "fill".into();
    assert!(app.win.add_pass(), "{:?}", app.win.status);
    std::fs::remove_dir_all(&dir).unwrap();
    app
}

fn input(size: Vec2, events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    }
}

/// A text that was drawn: its words, where it lies and what of it can be seen.
struct Drawn {
    text: String,
    place: Rect,
    room: Rect,
}

/// Draws some frames until the sizes settle and gives back the texts of the last one.
fn settle(ctx: &egui::Context, size: Vec2, draw: &mut dyn FnMut(&mut egui::Ui)) -> Vec<Drawn> {
    for _ in 0..5 {
        ctx.run_ui(input(size, Vec::new()), |ui| draw(ui))
            .drop_without_applying_deltas();
    }
    let out = ctx.run_ui(input(size, Vec::new()), |ui| draw(ui));
    let screen = Rect::from_min_size(Pos2::ZERO, size);
    let texts = out
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) if !t.galley.text().trim().is_empty() => Some(Drawn {
                text: t.galley.text().to_string(),
                place: c.shape.visual_bounding_rect(),
                room: c.clip_rect.intersect(screen),
            }),
            _ => None,
        })
        .collect();
    out.drop_without_applying_deltas();
    texts
}

/// What is cut at a side, and what egui itself complains of (two widgets with one identity is painted as a text that starts with a flame).
fn faults(texts: &[Drawn], at: &str, found: &mut Vec<String>) {
    for t in texts {
        if t.text.starts_with('\u{1f525}') {
            found.push(format!("{at}: {}", t.text));
        } else if t.place.min.x < t.room.min.x - 1.0 || t.place.max.x > t.room.max.x + 1.0 {
            found.push(format!(
                "{at}: cut '{}' at {:.0}..{:.0} in {:.0}..{:.0}",
                t.text, t.place.min.x, t.place.max.x, t.room.min.x, t.room.max.x
            ));
        }
    }
}

fn report(found: Vec<String>) {
    assert!(
        found.is_empty(),
        "{} faults, the first ones:\n{}",
        found.len(),
        found[..found.len().min(60)].join("\n")
    );
}

/// Presses the pointer on the first text that reads `label`.
fn click(ctx: &egui::Context, size: Vec2, draw: &mut dyn FnMut(&mut egui::Ui), label: &str) {
    let texts = settle(ctx, size, draw);
    let at = texts
        .iter()
        .find(|t| t.text == label)
        .unwrap_or_else(|| {
            let seen: Vec<&str> = texts.iter().map(|t| t.text.as_str()).collect();
            panic!("'{label}' is not drawn: {seen:?}")
        })
        .place
        .center();
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    for events in [
        vec![egui::Event::PointerMoved(at)],
        vec![button(true)],
        vec![button(false)],
    ] {
        ctx.run_ui(input(size, events), |ui| draw(ui))
            .drop_without_applying_deltas();
    }
}

#[test]
fn no_panel_cuts_a_word_at_the_sides_in_any_language() {
    let mut found = Vec::new();
    for lang in Lang::ALL {
        let mut app = full_app(lang, "fit");
        for width in [260.0, 420.0, 900.0] {
            for (name, panel) in PANELS {
                let ctx = egui::Context::default();
                app.camera_picture = None;
                let texts = settle(&ctx, Vec2::new(width, 4000.0), &mut |ui| {
                    panel(&mut app, ui)
                });
                faults(&texts, &format!("{lang:?} {width} {name}"), &mut found);
            }
        }
    }
    report(found);
}

#[test]
fn the_settings_of_every_mode_cut_nothing() {
    let mut found = Vec::new();
    for lang in Lang::ALL {
        let mut app = full_app(lang, "modes");
        for mode in MODES {
            app.win.set_mode(mode);
            for (name, panel) in [PANELS[0], PANELS[1], PANELS[4]] {
                let ctx = egui::Context::default();
                let texts = settle(&ctx, Vec2::new(260.0, 6000.0), &mut |ui| {
                    panel(&mut app, ui)
                });
                faults(&texts, &format!("{lang:?} {mode:?} {name}"), &mut found);
            }
        }
    }
    report(found);
}

#[test]
fn the_windows_of_the_tools_stay_inside_the_program_window() {
    let mut found = Vec::new();
    for lang in Lang::ALL {
        let mut app = full_app(lang, "tools");
        app.win.presets_pane.new_name = "birch".into();
        app.win.presets_pane.new_material = "wood/birch-plywood".into();
        assert!(
            app.win.preset_from_row(0),
            "{:?}",
            app.win.presets_pane.notes
        );
        assert!(app.win.preset_give(0, true));
        app.win.journal_pane.file_text = "jobs.journal".into();
        app.win.tests_pane.tests = vec![crate::server::MaterialTest {
            id: "rc-1".into(),
            material: "wood/birch-plywood".into(),
            kind: "cut".into(),
            power_pct: Some(35.0),
            speed_mm_min: Some(400.0),
            passes: Some(2.0),
            ..Default::default()
        }];
        app.win.tests_pane.chosen = Some(0);
        for size in [Vec2::new(760.0, 480.0), Vec2::new(1180.0, 760.0)] {
            for tool in [
                Tool::Presets,
                Tool::Live,
                Tool::Journal,
                Tool::Nest,
                Tool::MaterialTests,
            ] {
                app.tools = toolwin::Tools::default();
                app.tools.open(tool);
                let ctx = egui::Context::default();
                let texts = settle(&ctx, size, &mut |ui| app.tool_windows(ui.ctx()));
                faults(&texts, &format!("{lang:?} {} {tool:?}", size.x), &mut found);
            }
        }
    }
    report(found);
}

#[test]
fn the_whole_frame_draws_every_view_with_every_panel_in_front() {
    let mut found = Vec::new();
    for lang in [Lang::En, Lang::De, Lang::Ja] {
        for size in [Vec2::new(760.0, 480.0), Vec2::new(1180.0, 760.0)] {
            let mut shell = Shell::new(full_app(lang, "frame"));
            let ctx = egui::Context::default();
            for view in View::ALL {
                shell.app.borrow_mut().show_view(view);
                for panel in crate::panels::id::ALL {
                    shell
                        .app
                        .borrow_mut()
                        .pending_dock
                        .push(DockAction::ShowPanel(panel.to_string()));
                    let texts = settle(&ctx, size, &mut |ui| shell.draw(ui));
                    for t in texts.iter().filter(|t| t.text.starts_with('\u{1f525}')) {
                        found.push(format!("{lang:?} {} {view:?} {panel}: {}", size.x, t.text));
                    }
                }
            }
        }
    }
    report(found);
}

#[test]
fn the_notice_of_the_camera_is_whole_inside_the_picture_at_any_size() {
    let mut found = Vec::new();
    for lang in Lang::ALL {
        for size in [
            Vec2::new(200.0, 600.0),
            Vec2::new(900.0, 260.0),
            Vec2::new(900.0, 900.0),
        ] {
            let mut app = App::build(lang, None, false);
            let ctx = egui::Context::default();
            let texts = settle(&ctx, size, &mut |ui| app.panel_camera(ui));
            let notice = word(&words::NOTICE, lang);
            assert_eq!(
                texts.iter().filter(|t| t.text == notice).count(),
                1,
                "{lang:?} {size:?}"
            );
            faults(&texts, &format!("{lang:?} {size:?}"), &mut found);
        }
    }
    report(found);
}

#[test]
fn the_buttons_of_the_camera_change_the_view_and_take_a_picture() {
    let size = Vec2::new(700.0, 900.0);
    let lang = Lang::En;
    let mut app = App::build(lang, None, false);
    let ctx = egui::Context::default();
    let mut draw = |ui: &mut egui::Ui| app.panel_camera(ui);
    click(&ctx, size, &mut draw, word(&words::FROM_ABOVE, lang));
    click(&ctx, size, &mut draw, word(&words::TAKE, lang));
    assert!(app.win.camera_pane.from_above);
    assert_eq!(app.win.camera_pane.serial, 2);
    assert!(app.camera_picture.as_ref().is_some_and(|p| p.1));

    // a picture that was refused is told and is not taken again by itself
    app.win.camera_pane.shot = None;
    app.win.camera_pane.error = Some("no dots".into());
    let texts = settle(&ctx, size, &mut |ui| app.panel_camera(ui));
    assert!(texts.iter().any(|t| t.text == word(&words::FAILED, lang)));
    assert!(texts.iter().any(|t| t.text == "no dots"));
    assert_eq!(app.win.camera_pane.serial, 2);
}

#[test]
fn a_macro_is_armed_by_its_box_and_nothing_is_sent_without_a_server() {
    let size = Vec2::new(420.0, 4000.0);
    let mut app = full_app(Lang::En, "macro");
    let ctx = egui::Context::default();
    let mut draw = |ui: &mut egui::Ui| app.panel_jog(ui);
    click(&ctx, size, &mut draw, "park");
    click(&ctx, size, &mut draw, Msg::MacrosArm.tr(Lang::En));
    click(&ctx, size, &mut draw, "park");
    assert!(app.win.macros_armed);
    assert!(!app.win.server_active());
}

#[test]
fn the_presets_and_the_live_windows_answer_to_the_pointer() {
    let size = Vec2::new(1180.0, 900.0);
    let mut app = full_app(Lang::En, "pointer");
    app.tools.open(Tool::Presets);
    app.win.presets_pane.new_name = "birch".into();
    app.win.presets_pane.new_material = "wood/birch-plywood".into();
    let ctx = egui::Context::default();
    click(
        &ctx,
        size,
        &mut |ui| app.tool_windows(ui.ctx()),
        "Make a preset from the layer",
    );
    assert_eq!(app.win.presets_pane.book.presets.len(), 1);
    click(
        &ctx,
        size,
        &mut |ui| app.tool_windows(ui.ctx()),
        "Link to the layer",
    );
    assert_eq!(app.win.preset_of_row(0).as_deref(), Some("birch"));

    app.tools = toolwin::Tools::default();
    app.tools.open(Tool::Live);
    let ctx = egui::Context::default();
    click(&ctx, size, &mut |ui| app.tool_windows(ui.ctx()), "50 %");
    assert_eq!(app.win.live_pane.power_text, "50");
}
