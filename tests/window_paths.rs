// =============================================================================
// EH3D-PHOENIX-LASER - tests/window_paths.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The folders of `[paths] allowed` in the window: a settings file that the window loads keeps every file it reads or writes from then on to them, a later file can only narrow them and a
//! bad list leaves the window as it was. No screen and no machine. Everything is one test because the list is held by the process.

use std::fs;
use std::path::{Path, PathBuf};

use eh3d_phoenix_laser::lang::Lang;
use eh3d_phoenix_laser::pathlist;
use eh3d_phoenix_laser::window::{Status, Window};

const PICTURE: &str = "P2\n2 2\n255\n0 255\n255 0\n";
const PROGRAM: &str = "G21\nG90\nF600\nM4 S100\nG1 X10\nM5\nM2\n";

fn folder(tag: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("window_paths_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn put(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, text).unwrap();
    path
}

fn allowing(dir: &Path, list: &[&Path]) -> PathBuf {
    let names: Vec<String> = list.iter().map(|p| p.display().to_string()).collect();
    let name = format!("cfg{}.cfg", fs::read_dir(dir).unwrap().count());
    put(
        dir,
        &name,
        &format!("[paths]\nallowed = {}\n", names.join(";")),
    )
}

fn failure(w: &Window) -> String {
    match &w.status {
        Status::Failed(e) => e.clone(),
        other => panic!("not a failure: {other:?}"),
    }
}

#[test]
fn the_window_keeps_its_files_to_the_folders_of_the_settings_it_loads() {
    let root = folder("all");
    let inside = root.join("inside");
    let deeper = inside.join("deeper");
    let other = root.join("other");
    for d in [&inside, &deeper, &other] {
        fs::create_dir_all(d).unwrap();
    }
    for d in [&inside, &deeper, &other] {
        put(d, "p.pgm", PICTURE);
        put(d, "a.nc", PROGRAM);
    }
    let mut w = Window::new(Lang::En);

    // nothing holds yet: a file anywhere is read, and a settings file without the list changes nothing
    assert!(w.open_image(&other.join("p.pgm")), "{:?}", w.status);
    let plain = put(&other, "plain.cfg", "[machine]\ns_max = 1000\n");
    assert!(w.load_config(&plain), "{:?}", w.status);
    assert!(w.open_image(&other.join("p.pgm")), "{:?}", w.status);

    // a list with a folder that is not there is refused whole, and the window keeps what it had
    let missing = put(
        &inside,
        "missing.cfg",
        &format!(
            "[paths]\nallowed = {}\n",
            inside.join("not_there").display()
        ),
    );
    let before = w.config_path.clone();
    assert!(!w.load_config(&missing));
    assert!(failure(&w).contains("not_there"), "{}", failure(&w));
    assert_eq!(w.config_path, before);
    assert!(w.open_image(&other.join("p.pgm")), "{:?}", w.status);

    // the list holds from the file that brings it
    let ok = allowing(&inside, &[&inside]);
    assert!(w.load_config(&ok), "{:?}", w.status);
    assert!(w.open_image(&inside.join("p.pgm")), "{:?}", w.status);
    assert!(!w.open_image(&other.join("p.pgm")));
    assert!(failure(&w).contains("[paths] allowed"), "{}", failure(&w));
    assert!(!w.open_gcode(&other.join("a.nc")));
    assert!(failure(&w).contains("[paths] allowed"), "{}", failure(&w));
    // inside, the program is read: whatever its check says, it is not the folders that refuse it
    let _ = w.open_gcode(&inside.join("a.nc"));
    assert!(
        !matches!(&w.status, Status::Failed(e) if e.contains("[paths] allowed")),
        "{:?}",
        w.status
    );

    // writing: a library of materials is made inside and not outside, and a `..` that leads out is out
    assert!(!w.create_materials(&other.join("lib.cfg")));
    assert!(!other.join("lib.cfg").exists());
    assert!(failure(&w).contains("[paths] allowed"));
    let sneaky = inside.join("..").join("other").join("lib2.cfg");
    assert!(!w.create_materials(&sneaky));
    assert!(!other.join("lib2.cfg").exists());
    assert!(
        w.create_materials(&inside.join("lib.cfg")),
        "{:?}",
        w.status
    );
    // a library outside is not read either
    let lib_out = put(
        &other,
        "lib3.cfg",
        "[material a]\npower = 10\nspeed = 100\n",
    );
    assert!(!w.load_materials(&lib_out));
    assert!(failure(&w).contains("[paths] allowed"));

    // a settings file outside is not read, and one inside cannot reach outside the folders that hold
    assert!(!w.load_config(&plain));
    assert!(failure(&w).contains("[paths] allowed"));
    let widen = allowing(&inside, &[&other]);
    let kept = w.config_path.clone();
    assert!(!w.load_config(&widen));
    assert!(failure(&w).contains("outside"), "{}", failure(&w));
    assert_eq!(w.config_path, kept);
    assert!(!w.open_image(&other.join("p.pgm")));
    let wider = allowing(&inside, &[&inside, &root]);
    assert!(!w.load_config(&wider));

    // a file without the list changes nothing: the folders keep holding
    let silent = put(&inside, "silent.cfg", "[machine]\ns_max = 900\n");
    assert!(w.load_config(&silent), "{:?}", w.status);
    assert!(!w.open_image(&other.join("p.pgm")));

    // a list that narrows is taken, and then the folder that was left is out too
    let narrow = allowing(&inside, &[&deeper]);
    assert!(w.load_config(&narrow), "{:?}", w.status);
    assert!(w.open_image(&deeper.join("p.pgm")), "{:?}", w.status);
    assert!(!w.open_image(&inside.join("p.pgm")));
    assert!(!w.load_config(&silent));

    // only the command line sets the list from nothing, and an empty one lifts it
    pathlist::set(&[]).unwrap();
    assert!(w.open_image(&other.join("p.pgm")), "{:?}", w.status);
    let _ = fs::remove_dir_all(&root);
}
