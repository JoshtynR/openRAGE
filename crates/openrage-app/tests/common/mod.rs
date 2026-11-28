//! Shared helpers of the integration tests: scratch folders below Cargo's own temporary directory.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A folder of its own below `CARGO_TARGET_TMPDIR`, removed again when dropped.
pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new(name: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("openrage-app-{name}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn join(&self, rel: &str) -> PathBuf {
        self.0.join(rel)
    }

    /// Writes `data` to `rel` below the scratch folder (creating the folders) and returns the path.
    pub fn write(&self, rel: &str, data: &[u8]) -> PathBuf {
        let path = self.0.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, data).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A plain (unencrypted) IMG3 archive holding one entry, `a.txt` = `abc`.
pub fn plain_img_bytes() -> Vec<u8> {
    let names = b"a.txt\0";
    let mut out = Vec::new();
    for w in [0xA94E_2A52u32, 3, 1, (16 + names.len()) as u32] {
        out.extend(w.to_le_bytes());
    }
    out.extend(16u16.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    for w in [3u32, 0, 1] {
        out.extend(w.to_le_bytes());
    }
    out.extend(1u16.to_le_bytes());
    out.extend(2045u16.to_le_bytes());
    out.extend(names);
    out.resize(2048, 0);
    out.extend(b"abc");
    out.resize(4096, 0);
    out
}

/// Writes a plain IMG3 archive at `rel` holding `entries` (name, data); `a.txt` is removed again.
pub fn write_img(dir: &Scratch, rel: &str, entries: &[(&str, &[u8])]) -> PathBuf {
    use rage_rpf::gta4_editor::{ImgEdit, commit_img};
    let path = dir.write(rel, &plain_img_bytes());
    let mut edits: Vec<ImgEdit> =
        entries.iter().map(|(name, data)| ImgEdit::Set { name: (*name).to_owned(), data: data.to_vec() }).collect();
    edits.push(ImgEdit::Remove { name: "a.txt".into() });
    commit_img(&path, None, &edits).unwrap();
    path
}
