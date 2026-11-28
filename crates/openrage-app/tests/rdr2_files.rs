//! RDR2 folders: the cached indexes on disk, finding the game folder, and what is refused before keys are needed.

mod common;

use common::Scratch;
use openrage_app::install::{Op, apply};
use openrage_app::metaped::AssetIndex;
use openrage_app::rdr2::{self, Location, TextureIndex};

fn game() -> Scratch {
    let s = Scratch::new("rdr2");
    s.write("RDR2.exe", b"");
    s
}

#[test]
fn the_game_folder_is_the_nearest_folder_with_the_program() {
    let g = game();
    g.write("x64/data/file.ymt", b"");
    assert_eq!(rdr2::game_folder(&g.join("x64/data/file.ymt")).as_deref(), Some(g.path()));
    assert_eq!(rdr2::game_folder(g.path()).as_deref(), Some(g.path()));
    let other = Scratch::new("not-rdr2");
    assert_eq!(rdr2::game_folder(&other.join("a")), None);
}

#[test]
fn the_texture_index_is_saved_and_loaded_again() {
    let s = Scratch::new("rdr2-textures");
    let mut index = TextureIndex::default();
    index.dictionaries.push(Location { archive: "textures_0.rpf".into(), chain: vec![0x1234, 0xabcd_ef01] });
    index.textures.insert("rock_01".into(), 0);
    let path = s.join("cache/deeper/textures.tsv");
    index.save(&path).unwrap();
    let back = TextureIndex::load(&path).unwrap().unwrap();
    assert_eq!(back.dictionaries, index.dictionaries);
    assert_eq!(back.find("ROCK_01"), Some(&index.dictionaries[0]));
}

#[test]
fn a_missing_or_foreign_index_file_is_no_index() {
    let s = Scratch::new("rdr2-index-missing");
    assert!(TextureIndex::load(&s.join("none.tsv")).unwrap().is_none());
    let foreign = s.write("foreign.tsv", b"something else\n");
    assert!(TextureIndex::load(&foreign).unwrap().is_none());
    assert!(AssetIndex::load(&s.join("none.tsv")).unwrap().is_none());
    assert!(AssetIndex::load(&foreign).unwrap().is_none());
}

#[test]
fn an_index_that_cannot_be_read_is_an_error() {
    let s = Scratch::new("rdr2-index-folder");
    std::fs::create_dir_all(s.join("folder.tsv")).unwrap();
    assert!(TextureIndex::load(&s.join("folder.tsv")).is_err());
    assert!(AssetIndex::load(&s.join("folder.tsv")).is_err());
}

#[test]
fn the_asset_index_is_saved_and_loaded_again() {
    let s = Scratch::new("rdr2-assets");
    let index = AssetIndex::from_text(
        "openrage-rdr2-metapeds 1\nL\tpacks_0.rpf\t0000000a\nO\t00000001\t0\nM\t00000002\t0\t5\n",
    )
    .unwrap();
    let path = s.join("cache/assets.tsv");
    index.save(&path).unwrap();
    assert_eq!(AssetIndex::load(&path).unwrap().unwrap(), index);
}

#[test]
fn the_cache_paths_depend_on_the_game_folder() {
    let (a, b) = (game(), game());
    let (pa, pb) = (TextureIndex::default_path(a.path()), TextureIndex::default_path(b.path()));
    assert_ne!(pa, pb);
    let name = pa.unwrap().file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.starts_with("rdr2-textures-") && name.ends_with(".tsv"), "{name}");
    let assets = AssetIndex::default_path(a.path()).unwrap().file_name().unwrap().to_string_lossy().into_owned();
    assert!(assets.starts_with("rdr2-metapeds-") && assets.ends_with(".tsv"), "{assets}");
}

#[test]
fn a_change_to_a_file_that_is_no_archive_of_the_game_is_refused() {
    let g = game();
    let result = apply(g.path(), None, "nowhere.rpf", &[("a.txt".into(), Op::Set(b"x".to_vec()))], "x");
    let error = result.err().unwrap().to_string();
    assert!(error.starts_with("nowhere.rpf is not one of the game's archives"), "{error}");
    assert!(!g.join("lml/replace/.openrage/names.txt").exists());
}
