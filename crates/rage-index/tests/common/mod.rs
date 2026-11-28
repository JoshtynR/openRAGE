//! A scratch folder, synthetic game folders and helpers shared by the integration tests.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use rage_index::{Index, UpdateStats};
use rage_rpf::ArchiveWriter;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new() -> Self {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rage-index-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub fn game(&self) -> PathBuf {
        let dir = self.0.join("game");
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    pub fn index_path(&self) -> PathBuf {
        self.0.join("cache").join("index.sqlite")
    }

    pub fn open(&self) -> Index {
        Index::open(&self.index_path()).unwrap()
    }

    pub fn write(&self, rel: &str, data: &[u8]) -> PathBuf {
        let mut path = self.game();
        rel.split('/').for_each(|p| path.push(p));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, data).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn rpf7(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = ArchiveWriter::new();
    for (path, data) in files {
        w.add_file(path, data.to_vec()).unwrap();
    }
    w.build().unwrap()
}

pub fn update(index: &mut Index, game: &Path) -> UpdateStats {
    index.update(game, None, &AtomicBool::new(false), &mut |_| {}).unwrap()
}

pub fn gxt2(entries: &[(u32, &str)]) -> Vec<u8> {
    let mut out = b"2TXG".to_vec();
    out.extend((entries.len() as u32).to_le_bytes());
    let mut strings = Vec::new();
    let base = 8 + entries.len() * 8;
    for (hash, text) in entries {
        out.extend(hash.to_le_bytes());
        out.extend(((base + strings.len()) as u32).to_le_bytes());
        strings.extend(text.as_bytes());
        strings.push(0);
    }
    out.extend(strings);
    out
}

pub fn vpaths(index: &Index, query: &str) -> Vec<String> {
    index.search(query, 50, None).unwrap().hits.into_iter().map(|h| h.vpath).collect()
}
