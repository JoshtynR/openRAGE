//! Exporting a texture dictionary to openFormats files on disk and importing them back.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use openrage_app::openformats::{export, import, write_files};
use rage_formats::texture::{Dimension, Format, Texture};
use rage_formats::ytd::{Layout, Stored, TextureDictionary};
use rage_resource::Resource;

fn sandbox() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "openformats-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn texture(name: &str, fill: u8) -> Texture {
    let t = Texture {
        name: name.into(),
        width: 4,
        height: 4,
        depth: 1,
        levels: 1,
        format: Format::B8G8R8A8_UNORM,
        dimension: Dimension::Texture2D,
        usage: 0,
        data: Vec::new(),
    };
    let size = t.expected_size().unwrap();
    Texture { data: vec![fill; size], ..t }
}

fn game_file(textures: Vec<Texture>) -> (Resource, (u32, u32)) {
    let layout = Layout::Legacy;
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
    let file = rage_formats::ytd_write::rebuild(&dict).unwrap();
    let word = |i: usize| u32::from_le_bytes(file[i..i + 4].try_into().unwrap());
    (Resource::from_rsc7(&file).unwrap(), (word(8), word(12)))
}

#[test]
fn exported_files_are_written_below_the_folder_and_the_last_is_the_main_one() {
    let dir = sandbox();
    let (template, _) = game_file(vec![texture("alpha", 1), texture("beta", 2)]);
    let files = export(&template, "pack.ytd").unwrap();
    let main = write_files(&dir, &files).unwrap();
    assert_eq!(main, dir.join("pack.otd"));
    for f in &files {
        assert_eq!(std::fs::read(dir.join(&f.path)).unwrap(), f.data, "{}", f.path);
    }
    assert!(files.len() >= 5, "the .otd, a .otx and a .dds per texture");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn writing_no_files_is_an_error() {
    let dir = sandbox();
    let err = write_files(&dir, &[]).unwrap_err();
    assert_eq!(err.to_string(), "nothing to export");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn exported_files_import_back_without_changes_and_with_an_edited_texture() {
    let dir = sandbox();
    let (template, flags) = game_file(vec![texture("alpha", 1), texture("beta", 2)]);
    let main = write_files(&dir, &export(&template, "pack.ytd").unwrap()).unwrap();
    let same = import(&template, flags, "pack.ytd", &main).unwrap();
    assert!(same.file.is_none());
    assert_eq!(same.notes, ["the textures are the game file's"]);

    let (other, other_flags) = game_file(vec![texture("alpha", 1), texture("beta", 9)]);
    let changed = import(&other, other_flags, "pack.ytd", &main).unwrap();
    assert_eq!(changed.notes, ["1 texture change(s)"]);
    assert!(changed.file.is_some());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_missing_main_file_is_an_error_naming_the_path() {
    let dir = sandbox();
    let (template, flags) = game_file(vec![texture("alpha", 1)]);
    let err = import(&template, flags, "pack.ytd", &dir.join("absent.otd")).unwrap_err();
    assert!(err.to_string().contains("absent.otd"), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}
