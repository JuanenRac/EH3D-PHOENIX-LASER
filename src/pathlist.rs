// =============================================================================
// EH3D-PHOENIX-LASER - src/pathlist.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - the folders that the files of a command are kept to.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! A settings file can list the folders that the files of the command line are kept to (`[paths]` `allowed`). From then on a file that a command reads or writes has to be in one of them:
//! a file outside is refused, with the list in the error, before anything is read or written. A name is compared as the system resolves it, so a `..` or a link that leads out of the
//! folders is out, and a file that is not there yet counts by its folder. With no list nothing is kept to anything, and a folder of the list that is not there refuses the command (the
//! restriction never fails open). The list is held by the process: the command line sets it from the `--config` it is given, and the window takes it from the settings file it loads (`bind`, which never loosens a list that already holds). The library functions of the drawings and the tests set nothing, so they are bound only by what the process set.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

/// The folders the files of this process are kept to; none means no restriction.
static FOLDERS: RwLock<Vec<PathBuf>> = RwLock::new(Vec::new());

/// The folders of a list as the system resolves them. A folder that is not there, or is a file, is an error that names it.
pub fn resolve_folders(list: &[String]) -> Result<Vec<PathBuf>, String> {
    list.iter()
        .map(|name| {
            let name = name.trim();
            let folder = Path::new(name)
                .canonicalize()
                .map_err(|e| format!("[paths] allowed: '{name}' cannot be used: {e}"))?;
            if folder.is_dir() {
                Ok(folder)
            } else {
                Err(format!("[paths] allowed: '{name}' is not a folder"))
            }
        })
        .collect()
}

/// Keeps the files of this process to the folders of the list; an empty list lifts the restriction. When a folder cannot be used nothing changes and the error says which.
pub fn set(list: &[String]) -> Result<(), String> {
    let folders = resolve_folders(list)?;
    let mut held = FOLDERS.write().unwrap_or_else(|p| p.into_inner());
    *held = folders;
    Ok(())
}

/// The folders that hold after a settings file that is loaded while the program runs (the window) says `wanted`, with `current` as they are now. With no folders yet, the list of the file is
/// taken as it is. With folders set, the restriction never loosens: a file that lists no folder changes nothing, and a list may only narrow what holds (each of its folders has to be inside one
/// of the current ones); a list that reaches outside is refused, naming the folder.
pub fn narrow(current: &[PathBuf], wanted: Vec<PathBuf>) -> Result<Vec<PathBuf>, String> {
    if current.is_empty() {
        return Ok(wanted);
    }
    if wanted.is_empty() {
        return Ok(current.to_vec());
    }
    for folder in &wanted {
        if !current.iter().any(|c| folder.starts_with(c)) {
            return Err(format!(
                "[paths] allowed: '{}' is outside the folders that already hold",
                folder.display()
            ));
        }
    }
    Ok(wanted)
}

/// The way the window takes the `[paths] allowed` of a settings file it loads: the same list and the same checks as the command line, but never loosening what already holds (see `narrow`).
/// When a folder cannot be used, or the list reaches outside the current one, nothing changes and the error says which.
pub fn bind(list: &[String]) -> Result<(), String> {
    let wanted = resolve_folders(list)?;
    let mut held = FOLDERS.write().unwrap_or_else(|p| p.into_inner());
    let next = narrow(&held, wanted)?;
    *held = next;
    Ok(())
}

/// Whether a file is inside one of the `folders`. A file that exists is judged by where it really is; one that does not exist yet and is to be written is judged by its folder; one that
/// does not exist and is to be read passes, because the reading says so by itself. With no folders everything passes.
pub fn check_in(folders: &[PathBuf], path: &Path, writing: bool) -> Result<(), String> {
    if folders.is_empty() {
        return Ok(());
    }
    let resolved = match path.canonicalize() {
        Ok(p) => p,
        Err(_) if writing => {
            let Some(name) = path.file_name() else {
                return Err("the name of the file cannot be told".to_string());
            };
            let parent = match path.parent() {
                Some(p) if !p.as_os_str().is_empty() => p,
                _ => Path::new("."),
            };
            match parent.canonicalize() {
                Ok(dir) => dir.join(name),
                // the folder is not there either: the writing fails by itself
                Err(_) => return Ok(()),
            }
        }
        Err(_) => return Ok(()),
    };
    if folders.iter().any(|f| resolved.starts_with(f)) {
        Ok(())
    } else {
        let list: Vec<String> = folders.iter().map(|f| f.display().to_string()).collect();
        Err(format!(
            "not in a folder that [paths] allowed lists ({})",
            list.join("; ")
        ))
    }
}

fn held() -> Vec<PathBuf> {
    FOLDERS
        .read()
        .map(|g| g.clone())
        .unwrap_or_else(|p| p.into_inner().clone())
}

/// Whether the file may be read with the folders that are set.
pub fn check_read(path: &Path) -> Result<(), String> {
    check_in(&held(), path, false)
}

/// Whether the file may be written with the folders that are set.
pub fn check_write(path: &Path) -> Result<(), String> {
    check_in(&held(), path, true)
}

/// `std::fs::read` after the check of the folders: a file outside is an error of kind `PermissionDenied` that says why.
pub fn read_file(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    let path = path.as_ref();
    check_read(path).map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied, e))?;
    std::fs::read(path)
}

/// `std::fs::read_to_string` after the check of the folders.
pub fn read_text(path: impl AsRef<Path>) -> io::Result<String> {
    let path = path.as_ref();
    check_read(path).map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied, e))?;
    std::fs::read_to_string(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A folder of its own for each test, removed at the end.
    struct Dir(PathBuf);

    impl Dir {
        fn new(tag: &str) -> Dir {
            let dir = std::env::temp_dir()
                .join(format!("eh3d-laser-pathlist-{}-{tag}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Dir(dir)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn name(p: &Path) -> String {
        p.to_string_lossy().into_owned()
    }

    #[test]
    fn a_file_has_to_be_inside_one_of_the_folders_also_when_it_is_not_there_yet() {
        let d = Dir::new("inside");
        let inside = d.0.join("in");
        let other = d.0.join("other");
        let almost = d.0.join("in2");
        for dir in [&inside, &other, &almost, &inside.join("sub")] {
            fs::create_dir_all(dir).unwrap();
        }
        for file in [
            inside.join("a.svg"),
            other.join("b.svg"),
            almost.join("c.svg"),
        ] {
            fs::write(file, "x").unwrap();
        }
        let folders = resolve_folders(&[name(&inside)]).unwrap();
        assert!(check_in(&folders, &inside.join("a.svg"), false).is_ok());
        assert!(check_in(&folders, &other.join("b.svg"), false).is_err());
        // a file to be written that is not there yet counts by its folder
        assert!(check_in(&folders, &inside.join("new.nc"), true).is_ok());
        assert!(check_in(&folders, &other.join("new.nc"), true).is_err());
        // a `..` that leads out is out, for a file there and for one that is not, and one that stays in is in
        let sneaky = inside.join("..").join("other").join("b.svg");
        assert!(check_in(&folders, &sneaky, false).is_err());
        let sneaky_new = inside.join("..").join("other").join("new.nc");
        assert!(check_in(&folders, &sneaky_new, true).is_err());
        let stays = inside.join("sub").join("..").join("a.svg");
        assert!(check_in(&folders, &stays, false).is_ok());
        // a folder whose name only begins like the listed one is not inside it
        assert!(check_in(&folders, &almost.join("c.svg"), false).is_err());
        // a file that is not there and is to be read passes: the reading says so
        assert!(check_in(&folders, &other.join("none.svg"), false).is_ok());
        // the error names the list
        let e = check_in(&folders, &other.join("b.svg"), false).unwrap_err();
        assert!(e.contains("[paths] allowed") && e.contains("in"), "{e}");
        // two folders: a file of either is in
        let two = resolve_folders(&[name(&inside), name(&other)]).unwrap();
        assert!(check_in(&two, &other.join("b.svg"), false).is_ok());
        assert!(check_in(&two, &almost.join("c.svg"), false).is_err());
        // no folders: nothing is kept
        assert!(check_in(&[], &other.join("b.svg"), false).is_ok());
        assert!(check_in(&[], &other.join("new.nc"), true).is_ok());
    }

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn a_later_list_only_narrows_what_holds_and_never_loosens_it() {
        let cur = vec![p("/work/a"), p("/work/b")];
        // nothing holds yet: the list of the file is taken, an empty one included
        assert_eq!(narrow(&[], vec![p("/x")]).unwrap(), vec![p("/x")]);
        assert!(narrow(&[], vec![]).unwrap().is_empty());
        // a file that lists nothing changes nothing
        assert_eq!(narrow(&cur, vec![]).unwrap(), cur);
        // narrowing: a folder inside a current one, or a current one itself
        assert_eq!(
            narrow(&cur, vec![p("/work/a/sub")]).unwrap(),
            vec![p("/work/a/sub")]
        );
        assert_eq!(
            narrow(&cur, vec![p("/work/b")]).unwrap(),
            vec![p("/work/b")]
        );
        // reaching outside is refused and names the folder, also when only one of several is out
        let e = narrow(&cur, vec![p("/work")]).unwrap_err();
        assert!(e.contains("/work") && e.contains("outside"), "{e}");
        assert!(narrow(&cur, vec![p("/work/a"), p("/other")]).is_err());
        // a name that only begins like a current folder is not inside it
        assert!(narrow(&cur, vec![p("/work/a2")]).is_err());
    }

    #[test]
    fn narrow_with_a_fixed_seed_never_returns_a_folder_outside_the_current_ones() {
        // a small generator with a fixed seed: a failure is the same failure every time
        let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let folder = |next: &mut dyn FnMut() -> u64| {
            let depth = 1 + next() % 3;
            let mut out = PathBuf::from("/r");
            for _ in 0..depth {
                out.push(["a", "b", "c", "a2"][(next() % 4) as usize]);
            }
            out
        };
        for _ in 0..3000 {
            let n_cur = (next() % 3) as usize;
            let n_new = (next() % 3) as usize;
            let cur: Vec<PathBuf> = (0..n_cur).map(|_| folder(&mut next)).collect();
            let new: Vec<PathBuf> = (0..n_new).map(|_| folder(&mut next)).collect();
            match narrow(&cur, new.clone()) {
                Ok(got) if cur.is_empty() => assert_eq!(got, new),
                Ok(got) if new.is_empty() => assert_eq!(got, cur),
                Ok(got) => {
                    assert_eq!(got, new);
                    for f in &got {
                        assert!(cur.iter().any(|c| f.starts_with(c)), "{f:?} {cur:?}");
                    }
                }
                Err(_) => {
                    assert!(!cur.is_empty() && !new.is_empty());
                    assert!(new.iter().any(|f| !cur.iter().any(|c| f.starts_with(c))));
                }
            }
        }
    }

    #[test]
    fn a_folder_that_is_not_there_or_is_a_file_cannot_be_listed() {
        let d = Dir::new("bad");
        let file = d.0.join("f.txt");
        fs::write(&file, "x").unwrap();
        let e = resolve_folders(&[name(&d.0.join("missing"))]).unwrap_err();
        assert!(e.contains("missing"), "{e}");
        let e = resolve_folders(&[name(&file)]).unwrap_err();
        assert!(e.contains("not a folder"), "{e}");
        assert!(resolve_folders(&[]).unwrap().is_empty());
        // spaces around a name are not part of it
        assert_eq!(
            resolve_folders(&[format!("  {}  ", name(&d.0))])
                .unwrap()
                .len(),
            1
        );
        // one bad name refuses the whole list
        assert!(resolve_folders(&[name(&d.0), name(&d.0.join("missing"))]).is_err());
    }
}
