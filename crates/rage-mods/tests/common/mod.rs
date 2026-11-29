//! Scratch folders and synthetic archives for the integration tests.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use rage_rpf::ArchiveWriter;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// A unique folder below the build's temp directory, removed on drop.
pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new() -> Self {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rage-mods-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Writes `data` at `rel` (parts split at `/`), creating folders.
    pub fn write(&self, rel: &str, data: &[u8]) -> PathBuf {
        let mut path = self.0.clone();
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

/// An RPF7 archive holding the given files (paths may contain `/`).
pub fn rpf7(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = ArchiveWriter::new();
    for (path, data) in files {
        w.add_file(path, data.to_vec()).unwrap();
    }
    w.build().unwrap()
}

fn push_words(out: &mut Vec<u8>, words: &[u32]) {
    words.iter().for_each(|w| out.extend_from_slice(&w.to_le_bytes()));
}

/// A plain IMG3 whose entries are `(name, data)`; each starts on its own 2048-byte block.
pub fn img3(files: &[(&str, &[u8])]) -> Vec<u8> {
    let names: Vec<u8> = files.iter().flat_map(|(n, _)| n.bytes().chain([0])).collect();
    let toc_len = files.len() * 16 + names.len();
    let first_block = (20 + toc_len).div_ceil(2048);
    let mut out = Vec::new();
    push_words(&mut out, &[0xA94E_2A52, 3, files.len() as u32, toc_len as u32]);
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    let mut block = first_block;
    for (_, data) in files {
        let blocks = data.len().div_ceil(2048).max(1);
        push_words(&mut out, &[data.len() as u32, 0, block as u32]);
        out.extend_from_slice(&(blocks as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        block += blocks;
    }
    out.extend_from_slice(&names);
    out.resize(first_block * 2048, 0);
    for (_, data) in files {
        out.extend_from_slice(data);
        out.resize(out.len().div_ceil(2048).max(1) * 2048, 0);
    }
    out
}

/// A plain RPF2 with files in the root and in one folder `data`; file data
/// starts at 0x1000, every file on its own 0x800 boundary.
pub fn rpf2(root_files: &[(&str, &[u8])], data_files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut names = vec![0u8];
    let mut name_at = |name: &str| {
        let at = names.len() as u32;
        names.extend_from_slice(name.as_bytes());
        names.push(0);
        at
    };
    let total = 2 + root_files.len() + data_files.len();
    let mut toc: Vec<u32> = vec![0, 1, 0x8000_0001, 1 + root_files.len() as u32];
    let data_first = 2 + root_files.len();
    toc.extend([name_at("data"), 1, 0x8000_0000 | data_first as u32, data_files.len() as u32]);
    let mut offset = 0x1000u32;
    let mut body = Vec::new();
    for (name, data) in root_files.iter().chain(data_files) {
        toc.extend([name_at(name), data.len() as u32, offset, data.len() as u32]);
        body.resize((offset - 0x1000) as usize, 0);
        body.extend_from_slice(data);
        offset += (data.len() as u32).div_ceil(0x800).max(1) * 0x800;
    }
    let mut table: Vec<u8> = toc.iter().flat_map(|w| w.to_le_bytes()).collect();
    table.extend_from_slice(&names);
    let mut out = b"RPF2".to_vec();
    push_words(&mut out, &[table.len() as u32, total as u32, 0, 0, 0]);
    out.resize(0x800, 0);
    out.extend_from_slice(&table);
    out.resize(0x1000, 0);
    out.extend_from_slice(&body);
    out
}
