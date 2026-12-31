// =============================================================================
// EH3D-PHOENIX-LASER - src/outside.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! The files the window has read or written and somebody else changed since: an editor on the settings file, another window on the book of presets or a file of objects, a program on the
//! G-code that was written. What is remembered is a mark of the content, not the date of the file, so a file that was only copied or touched is not taken for a changed one.

use crate::lang::Lang;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

fn mark(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

fn key(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// What each file held the last time the window read or wrote it.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    files: HashMap<PathBuf, u64>,
    /// The file a write was just held back for, as it was then.
    armed: Option<(PathBuf, u64)>,
}

impl Seen {
    /// Remembers what the file holds now; a file that cannot be read is forgotten.
    pub fn remember(&mut self, path: &Path) {
        match std::fs::read(path) {
            Ok(bytes) => {
                self.files.insert(key(path), mark(&bytes));
            }
            Err(_) => {
                self.files.remove(&key(path));
            }
        }
    }

    /// Whether the file holds something else than what was remembered. A file that was never remembered, or that is gone, has not changed: there is nothing to write over.
    pub fn changed(&self, path: &Path) -> bool {
        match (self.files.get(&key(path)), std::fs::read(path)) {
            (Some(known), Ok(bytes)) => *known != mark(&bytes),
            _ => false,
        }
    }

    /// What the person is told when a write is held back because the file is there, or `None` when it may be written: a file that is there is replaced only when the same order is
    /// given again and it still holds the same.
    pub fn refuse_write(&mut self, path: &Path, lang: Lang) -> Option<String> {
        let bytes = std::fs::read(path).ok()?;
        let now = (key(path), mark(&bytes));
        if self.armed.as_ref() == Some(&now) {
            self.armed = None;
            self.remember(path);
            return None;
        }
        self.armed = Some(now);
        let text = if self.changed(path) {
            refusal(path, lang)
        } else {
            there_already(path, lang)
        };
        self.remember(path);
        Some(text)
    }

    /// Whether a write must be held back: the file changed outside. It is remembered as it is now, so that the same order given again writes it.
    pub fn refuse_once(&mut self, path: &Path) -> bool {
        let changed = self.changed(path);
        if changed {
            self.remember(path);
        }
        changed
    }
}

/// What the person is told when a file was not written because it is there already.
fn there_already(path: &Path, lang: Lang) -> String {
    let text = match lang {
        Lang::En => "already exists. Nothing was written; save again to replace it",
        Lang::Es => "ya existe. No se ha escrito nada; guarda otra vez para sustituirlo",
        Lang::It => "esiste già. Non è stato scritto nulla; salva di nuovo per sostituirlo",
        Lang::De => {
            "existiert bereits. Nichts wurde geschrieben; erneut speichern, um sie zu ersetzen"
        }
        Lang::Fr => "existe déjà. Rien n’a été écrit ; enregistrez à nouveau pour le remplacer",
        Lang::Pt => "já existe. Nada foi escrito; guarde outra vez para o substituir",
        Lang::Zh => "已存在。未写入任何内容；再次保存即可替换",
        Lang::Ja => {
            "はすでに存在します。何も書き込んでいません。置き換えるにはもう一度保存してください"
        }
    };
    format!("{}: {text}", path.display())
}

/// What the person is told when a save was not done because the file was changed outside.
pub fn refusal(path: &Path, lang: Lang) -> String {
    let text = match lang {
        Lang::En => "changed outside this window since it was read or written. Nothing was saved; save again to write it anyway",
        Lang::Es => "cambiado fuera de esta ventana desde que se leyó o escribió. No se ha guardado nada; guarda otra vez para escribirlo igualmente",
        Lang::It => "modificato fuori da questa finestra da quando è stato letto o scritto. Non è stato salvato nulla; salva di nuovo per scriverlo comunque",
        Lang::De => "seit dem Lesen oder Schreiben außerhalb dieses Fensters geändert. Nichts wurde gespeichert; erneut speichern, um trotzdem zu schreiben",
        Lang::Fr => "modifié hors de cette fenêtre depuis sa lecture ou son écriture. Rien n’a été enregistré ; enregistrez à nouveau pour l’écrire malgré tout",
        Lang::Pt => "alterado fora desta janela desde que foi lido ou escrito. Nada foi guardado; guarde outra vez para o escrever mesmo assim",
        Lang::Zh => "读取或写入后已在本窗口之外被修改。未保存任何内容；再次保存即可写入",
        Lang::Ja => "読み書きした後にこのウィンドウの外で変更されました。何も保存していません。それでも書き込むにはもう一度保存してください",
    };
    format!("{}: {text}", path.display())
}
