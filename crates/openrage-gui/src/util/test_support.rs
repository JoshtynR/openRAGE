//! Builders shared by the unit tests of the browsing modules: a headless window, the thread-local app state,
//! scratch folders and small synthetic archives.

use std::fs;
use std::sync::atomic::AtomicUsize;

use rage_formats::texture::{Dimension, Format, Texture};
use rage_formats::ytd::{Layout, Stored, TextureDictionary};
use rage_rpf::ArchiveWriter;

use crate::*;

/// A folder of its own below the workspace's `target/tmp`, removed again when dropped (also after a panic).
pub(crate) struct Scratch(PathBuf);

impl Scratch {
    pub(crate) fn new(name: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("target")
            .join("tmp")
            .join("openrage-gui-tests")
            .join(format!("{name}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch folder");
        Self(dir)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    pub(crate) fn write(&self, rel: &str, data: &[u8]) -> PathBuf {
        let path = self.0.join(rel);
        fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        fs::write(&path, data).expect("file");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The main window on Slint's testing backend (no display, no GPU, no event loop) for this thread.
pub(crate) fn headless() -> AppWindow {
    thread_local! {
        static BACKEND_SET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if !BACKEND_SET.replace(true) {
        i_slint_backend_testing::init_no_event_loop();
    }
    AppWindow::new().expect("the main window builds")
}

/// Installs the thread's app state: default settings, the given game folder, no keys.
pub(crate) fn install_app(game_dir: Option<&Path>) {
    let app = initial_app(Config::default(), game_dir.map(Path::to_path_buf), None);
    APP.with(|a| *a.borrow_mut() = Some(app));
}

pub(crate) fn item(name: &str, kind: ItemKind) -> Item {
    Item { name: name.into(), kind, size: 0, info: String::new(), entry: None, vpath: None, mark: None, detail: None }
}

pub(crate) fn listing(vpath: &str, location: Location, items: Vec<Item>) -> Listing {
    Listing { vpath: vpath.into(), origin: Origin::Base, location, items }
}

/// Sets the open listing and shows every item (unsorted), as a freshly shown folder would.
pub(crate) fn show_items(vpath: &str, location: Location, items: Vec<Item>) {
    with_app(|a| {
        a.visible = (0..items.len()).collect();
        a.listing = Some(listing(vpath, location, items));
    });
}

fn texture(name: &str, size: u32, format: Format, fill: u8) -> Texture {
    let t = Texture {
        name: name.into(),
        width: size,
        height: size,
        depth: 1,
        levels: 1,
        format,
        dimension: Dimension::Texture2D,
        usage: 20,
        data: Vec::new(),
    };
    let n = t.expected_size().expect("size");
    Texture { data: vec![fill; n], ..t }
}

/// A texture dictionary resource with `alpha` (8x8, BC1) and `beta` (4x4, BGRA).
pub(crate) fn ytd_bytes() -> Vec<u8> {
    let layout = Layout::Legacy;
    let textures = vec![texture("alpha", 8, Format::BC1_UNORM, 1), texture("beta", 4, Format::B8G8R8A8_UNORM, 2)];
    let mut root = vec![0u8; 64];
    root[8] = 1;
    let dict = TextureDictionary {
        stored: textures.iter().map(|_| Stored { template: vec![0; layout.texture_size()], data_ptr: 0 }).collect(),
        textures,
        errors: Vec::new(),
        layout,
        version: 13,
        root,
    };
    rage_formats::ytd_write::rebuild(&dict).expect("ytd")
}

/// A GTA V archive: `data/hello.txt`, `data/config.xml`, `textures/test.ytd`, `inner.rpf`, `sounds.awc`.
pub(crate) fn sample_archive() -> Vec<u8> {
    let mut inner = ArchiveWriter::new();
    inner.add_file("deep/note.txt", b"nested note\n".to_vec()).expect("inner file");
    let mut w = ArchiveWriter::new();
    w.add_file("data/hello.txt", b"hello".to_vec()).expect("file");
    w.add_file("data/config.xml", b"<a/>".to_vec()).expect("file");
    w.add_resource_file("textures/test.ytd", ytd_bytes()).expect("resource");
    w.add_file("inner.rpf", inner.build().expect("inner")).expect("nested");
    w.add_file("sounds.awc", awc_bytes()).expect("awc");
    w.build().expect("archive")
}

/// An audio container with one PCM sound (id 7, 2 seconds at 8 kHz, 8 bytes of data).
pub(crate) fn awc_bytes() -> Vec<u8> {
    let mut format = vec![0u8; 24];
    format[0..4].copy_from_slice(&16_000u32.to_le_bytes());
    format[8..10].copy_from_slice(&8000u16.to_le_bytes());
    let data = vec![0u8; 8];
    let head = 16 + 4 + 2 * 8;
    let word = |kind: u8, size: usize, offset: usize| ((kind as u64) << 56) | ((size as u64) << 28) | offset as u64;
    let mut out = Vec::new();
    out.extend(0x5441_4441u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend(1u32.to_le_bytes());
    out.extend((head as u32).to_le_bytes());
    out.extend((7u32 | 2 << 29).to_le_bytes());
    out.extend(word(rage_formats::awc::CHUNK_FORMAT, format.len(), head).to_le_bytes());
    out.extend(word(rage_formats::awc::CHUNK_DATA, data.len(), head + format.len()).to_le_bytes());
    out.extend(format);
    out.extend(data);
    out
}

/// A plain GTA IV image holding `entries` (name, data).
pub(crate) fn img_bytes(scratch: &Scratch, entries: &[(&str, &[u8])]) -> PathBuf {
    use rage_rpf::gta4_editor::{ImgEdit, commit_img};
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
    let path = scratch.write("game/pc/models.img", &out);
    let mut edits: Vec<ImgEdit> =
        entries.iter().map(|(name, data)| ImgEdit::Set { name: (*name).to_owned(), data: data.to_vec() }).collect();
    edits.push(ImgEdit::Remove { name: "a.txt".into() });
    commit_img(&path, None, &edits).expect("image");
    path
}

/// A scratch game folder (GTA V layout) with `common.rpf`, a loose `readme.txt` and a `mods` folder.
pub(crate) fn game_folder() -> Scratch {
    let scratch = Scratch::new("game");
    scratch.write("game/common.rpf", &sample_archive());
    scratch.write("game/readme.txt", b"loose");
    scratch.write("game/GTA5.exe", b"");
    fs::create_dir_all(scratch.path().join("game/mods/x64")).expect("mods");
    scratch
}

pub(crate) fn game_path(scratch: &Scratch) -> PathBuf {
    scratch.path().join("game")
}

/// Lists `vpath` of the game folder and makes it the open listing, with every item visible in order.
pub(crate) fn open_listing(game: &Path, vpath: &str) {
    let (listing, _) = browser::list(game, vpath, None, false).unwrap_or_else(|e| panic!("{vpath}: {e}"));
    with_app(|a| {
        a.visible = (0..listing.items.len()).collect();
        a.listing = Some(listing);
        a.selected = None;
    });
}

/// The index of the item called `name` in the open listing.
pub(crate) fn index_of(name: &str) -> usize {
    with_app(|a| a.listing.as_ref().and_then(|l| l.items.iter().position(|i| i.name == name)))
        .unwrap_or_else(|| panic!("{name} is not in the open listing"))
}
