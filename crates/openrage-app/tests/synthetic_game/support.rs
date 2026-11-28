use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use rage_formats::texture::{Dimension, Format, Texture};
use rage_formats::ytd::{Layout, Stored, TextureDictionary};
use rage_rpf::ArchiveWriter;

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A game folder in the target directory's scratch space, removed when dropped.
pub struct Game {
    pub root: PathBuf,
}

impl Game {
    pub fn new() -> Self {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("openrage-app-game-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    /// Writes `bytes` to `relative` below the game folder.
    pub fn put(&self, relative: &str, bytes: &[u8]) {
        let path = self.root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    /// Writes an archive with these plain files.
    pub fn archive(&self, relative: &str, files: &[(&str, &[u8])]) {
        self.put(relative, &build(files, &[]));
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// An archive's bytes: plain files and nested archives.
pub fn build(files: &[(&str, &[u8])], nested: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut writer = ArchiveWriter::new();
    for (path, data) in files {
        writer.add_file(path, data.to_vec()).unwrap();
    }
    for (path, data) in nested {
        writer.add_file(path, data.clone()).unwrap();
    }
    writer.build().unwrap()
}

/// An archive with one resource file (a texture dictionary), whatever its name says.
pub fn archive_with_resource(name: &str) -> Vec<u8> {
    let mut writer = ArchiveWriter::new();
    writer.add_resource_file(name, ytd_file()).unwrap();
    writer.build().unwrap()
}

pub fn ytd_file() -> Vec<u8> {
    let mut texture = Texture {
        name: "t".into(),
        width: 4,
        height: 4,
        depth: 1,
        levels: 1,
        format: Format::B8G8R8A8_UNORM,
        dimension: Dimension::Texture2D,
        usage: 20,
        data: Vec::new(),
    };
    texture.data = vec![0; texture.expected_size().unwrap()];
    let mut root = vec![0u8; 64];
    root[8] = 1;
    let dict = TextureDictionary {
        stored: vec![Stored { template: vec![0; Layout::Legacy.texture_size()], data_ptr: 0 }],
        textures: vec![texture],
        errors: Vec::new(),
        layout: Layout::Legacy,
        version: 13,
        root,
    };
    rage_formats::ytd_write::rebuild(&dict).unwrap()
}
