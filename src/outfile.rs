// =============================================================================
// EH3D-PHOENIX-LASER - src/outfile.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The files the command line writes: one that is already there is not written over unless `--replace` was given. The files that are kept up to date on purpose (a journal, a counter, a library of
//! materials, a project) do not come through here. The window asks on its own.

use eh3d_phoenix_laser::lang::Lang;
use eh3d_phoenix_laser::window::{write_atomic, write_atomic_bytes};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

static REPLACE: AtomicBool = AtomicBool::new(false);

/// What `--replace` of this run said.
pub fn set_replace(replace: bool) {
    REPLACE.store(replace, Ordering::Relaxed);
}

/// The refusal of a file that is there, in the language of the system, in the order of [`Lang::ALL`].
const THERE: [&str; 8] = [
    "the file is already there and was not written over; give --replace to write over it",
    "el fichero ya existe y no se ha sobrescrito; añada --replace para sobrescribirlo",
    "die Datei ist schon vorhanden und wurde nicht überschrieben; mit --replace wird sie überschrieben",
    "le fichier existe déjà et n'a pas été écrasé ; ajoutez --replace pour l'écraser",
    "il file esiste già e non è stato sovrascritto; aggiungete --replace per sovrascriverlo",
    "ファイルは既に存在するため上書きしませんでした。上書きするには --replace を付けてください",
    "文件已存在，未被覆盖；要覆盖请添加 --replace",
    "o ficheiro já existe e não foi substituído; acrescente --replace para o substituir",
];

fn refusal(path: &Path, lang: Lang) -> String {
    let i = Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0);
    format!("{}: {}", path.display(), THERE[i])
}

/// Refuses a file that is already there (a link too, also one that leads nowhere) when `--replace` was not given. A folder is left to the write, which says what it is.
pub fn free(path: &Path) -> Result<(), String> {
    if !REPLACE.load(Ordering::Relaxed)
        && std::fs::symlink_metadata(path).is_ok_and(|m| !m.is_dir())
    {
        return Err(refusal(path, Lang::from_env()));
    }
    Ok(())
}

/// Writes a text file in one step, after [`free`].
pub fn write_text(path: &Path, text: &str) -> Result<(), String> {
    free(path)?;
    write_atomic(path, text)
}

/// Writes a binary file in one step, after [`free`].
pub fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    free(path)?;
    write_atomic_bytes(path, bytes)
}
