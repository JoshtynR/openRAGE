//! The overlay of the game folder and its `mods` folder (and the GTA IV / RDR2 counterparts).

mod common;

use common::{Scratch, rpf7};
use rage_mods::overlay::{
    LML_REPLACE_FOLDER, MODS_FOLDER, UPDATE_FOLDER, folder_name, is_rdr2, rdr2_rel, rdr2_split, rdr2_vpath,
};
use rage_mods::{ModFileKind, Origin, mods_dir, overlay_path, resolve, scan};
use rage_rpf::RpfError;
use rage_rpf::vfs::Node;

fn rdr2_game() -> Scratch {
    let game = Scratch::new();
    game.write("RDR2.exe", b"");
    game.write("update_4.rpf", &rpf7(&[("x64/data/foo.ymt", b"original"), ("x64/other.txt", b"other")]));
    game
}

#[test]
fn the_overlay_folder_depends_on_the_game() {
    let gta5 = Scratch::new();
    assert_eq!(folder_name(gta5.path()), MODS_FOLDER);
    assert!(!is_rdr2(gta5.path()));
    let gta4 = Scratch::new();
    gta4.write("GTAIV.exe", b"");
    assert_eq!(folder_name(gta4.path()), UPDATE_FOLDER);
    let rdr2 = rdr2_game();
    assert_eq!(folder_name(rdr2.path()), LML_REPLACE_FOLDER);
    assert!(is_rdr2(rdr2.path()));
}

#[test]
fn the_mods_folder_is_found_regardless_of_case() {
    let game = Scratch::new();
    assert_eq!(mods_dir(game.path()), None);
    game.write("MODS/a.txt", b"x");
    let found = mods_dir(game.path()).unwrap();
    assert!(found.is_dir());
    assert_eq!(found.file_name().unwrap(), "MODS");
}

#[test]
fn a_file_named_mods_is_not_a_mods_folder() {
    let game = Scratch::new();
    game.write("mods", b"not a folder");
    assert_eq!(mods_dir(game.path()), None);
    assert!(scan(game.path()).is_empty());
}

#[test]
fn the_rdr2_replace_folder_is_found_below_lml() {
    let game = rdr2_game();
    assert_eq!(mods_dir(game.path()), None);
    game.write("lml/replace/update_4/x64/data/foo.ymt", b"mod");
    let found = mods_dir(game.path()).unwrap();
    assert_eq!(found, game.path().join("lml").join("replace"));
}

#[test]
fn rdr2_relative_paths_drop_the_archive_extension() {
    assert_eq!(rdr2_rel("update_4.rpf", "x64/data/foo.ymt"), "update_4/x64/data/foo.ymt");
    assert_eq!(rdr2_rel("UPDATE_4.RPF", "a"), "UPDATE_4/a");
    assert_eq!(rdr2_rel("dir/pack.rpf", ""), "dir/pack");
    assert_eq!(rdr2_rel("noext", "a"), "noext/a");
    assert_eq!(rdr2_rel("rpf", "a"), "rpf/a");
    assert_eq!(rdr2_rel("", ""), "");
}

#[test]
fn an_rdr2_path_is_split_at_its_top_level_archive() {
    let game = rdr2_game();
    let split = |p: &str| rdr2_split(game.path(), p);
    assert_eq!(
        split("update_4.rpf/x64/data/foo.ymt"),
        Some(("update_4.rpf".to_owned(), "x64/data/foo.ymt".to_owned()))
    );
    assert_eq!(split("UPDATE_4.RPF\\x64\\data"), Some(("update_4.rpf".to_owned(), "x64/data".to_owned())));
    assert_eq!(split("update_4.rpf"), Some(("update_4.rpf".to_owned(), String::new())));
    assert_eq!(split("missing.rpf/x"), None);
    assert_eq!(split("plain/folder/file.txt"), None);
    assert_eq!(split(""), None);
}

#[test]
fn an_rdr2_replace_path_names_its_archive() {
    let game = rdr2_game();
    assert_eq!(rdr2_vpath(game.path(), "update_4/x64/data/foo.ymt").as_deref(), Some("update_4.rpf/x64/data/foo.ymt"));
    assert_eq!(rdr2_vpath(game.path(), "UPDATE_4/a.txt").as_deref(), Some("update_4.rpf/a.txt"));
    assert_eq!(rdr2_vpath(game.path(), "unknown/a.txt"), None);
    assert_eq!(rdr2_vpath(game.path(), "update_4"), None, "a bare archive name has no inner path");
    assert_eq!(rdr2_vpath(game.path(), ""), None);
}

#[test]
fn the_overlay_path_follows_the_existing_case() {
    let game = Scratch::new();
    game.write("mods/Data/File.TXT", b"x");
    let p = overlay_path(game.path(), "data/file.txt").unwrap();
    assert_eq!(p.file_name().unwrap(), "File.TXT");
    assert!(p.is_file());
}

#[test]
fn the_overlay_path_is_in_the_mods_folder_as_it_is_spelled() {
    let game = Scratch::new();
    game.write("MODS/x.txt", b"x");
    let p = overlay_path(game.path(), "data/new.txt").unwrap();
    assert_eq!(p, game.path().join("MODS").join("data/new.txt"));
}

#[test]
fn the_overlay_path_of_a_missing_file_is_below_the_mods_folder() {
    let game = Scratch::new();
    game.write("x.txt", b"x");
    let p = overlay_path(game.path(), "common.rpf").unwrap();
    assert_eq!(p, game.path().join("mods").join("common.rpf"));
    assert!(!p.exists());
}

#[test]
fn the_gta4_overlay_path_is_in_the_update_folder() {
    let game = Scratch::new();
    game.write("GTAIV.exe", b"");
    assert_eq!(overlay_path(game.path(), "pc/a.img").unwrap(), game.path().join("update").join("pc").join("a.img"));
}

#[test]
fn the_rdr2_overlay_path_is_below_lml_replace() {
    let game = rdr2_game();
    let p = overlay_path(game.path(), "update_4.rpf/x64/data/foo.ymt").unwrap();
    let expected = game.path().join("lml").join("replace").join("update_4").join("x64").join("data").join("foo.ymt");
    assert_eq!(p, expected);
    assert_eq!(overlay_path(game.path(), "not_an_archive/x"), None);
}

#[test]
fn scan_lists_replacements_new_files_and_sizes_in_a_sorted_order() {
    let game = Scratch::new();
    game.write("a.rpf", &rpf7(&[("x.txt", b"1")]));
    game.write("mods/A.RPF", b"12345");
    game.write("mods/new/Zed.img", b"123");
    game.write("mods/new/alpha.txt", b"1234567");
    game.write("mods/b.bin", b"");
    let files = scan(game.path());
    let summary: Vec<(&str, ModFileKind, u64, bool)> =
        files.iter().map(|f| (f.rel.as_str(), f.kind, f.size, f.is_archive)).collect();
    assert_eq!(
        summary,
        [
            ("A.RPF", ModFileKind::Replaces, 5, true),
            ("b.bin", ModFileKind::New, 0, false),
            ("new/alpha.txt", ModFileKind::New, 7, false),
            ("new/Zed.img", ModFileKind::New, 3, true),
        ]
    );
}

#[test]
fn scan_ignores_the_openrage_folder() {
    let game = Scratch::new();
    game.write("mods/.openrage/journal.json", b"{}");
    game.write("mods/.OPENRAGE/originals/x.rpf", b"x");
    game.write("mods/real.txt", b"x");
    let files = scan(game.path());
    assert_eq!(files.iter().map(|f| f.rel.as_str()).collect::<Vec<_>>(), ["real.txt"]);
}

#[test]
fn a_game_without_a_mods_folder_scans_empty() {
    let game = Scratch::new();
    game.write("a.rpf", b"x");
    assert!(scan(game.path()).is_empty());
}

#[test]
fn rdr2_scan_maps_replace_files_to_their_archives() {
    let game = rdr2_game();
    game.write("lml/replace/update_4/x64/data/foo.ymt", b"mod");
    game.write("lml/replace/stray/readme.txt", b"hi");
    let files = scan(game.path());
    let summary: Vec<(&str, ModFileKind)> = files.iter().map(|f| (f.rel.as_str(), f.kind)).collect();
    assert_eq!(
        summary,
        [("stray/readme.txt", ModFileKind::New), ("update_4.rpf/x64/data/foo.ymt", ModFileKind::Replaces)]
    );
}

fn node_is_dir(node: &Node) -> bool {
    matches!(node, Node::Dir(_) | Node::ArchiveDir(..) | Node::Gta4Dir(..))
}

#[test]
fn without_a_mods_folder_everything_is_base() {
    let game = Scratch::new();
    game.write("common.rpf", &rpf7(&[("a.txt", b"base")]));
    let (node, origin) = resolve(game.path(), "common.rpf/a.txt", None).unwrap();
    assert_eq!(origin, Origin::Base);
    assert!(matches!(node, Node::ArchiveFile(..)));
}

#[test]
fn a_file_only_in_the_game_is_base_even_with_a_mods_folder() {
    let game = Scratch::new();
    game.write("common.rpf", &rpf7(&[("a.txt", b"base")]));
    game.write("mods/other.txt", b"x");
    let (_, origin) = resolve(game.path(), "common.rpf/a.txt", None).unwrap();
    assert_eq!(origin, Origin::Base);
}

#[test]
fn a_replaced_archive_is_taken_from_mods() {
    let game = Scratch::new();
    game.write("common.rpf", &rpf7(&[("a.txt", b"base")]));
    game.write("mods/common.rpf", &rpf7(&[("a.txt", b"modded")]));
    let (node, origin) = resolve(game.path(), "common.rpf/a.txt", None).unwrap();
    assert_eq!(origin, Origin::Mods);
    match node {
        Node::ArchiveFile(rpf, id) => assert_eq!(rpf.read(id).unwrap(), b"modded"),
        _ => panic!("expected an archive file"),
    }
}

#[test]
fn a_folder_that_only_mods_has_resolves_from_mods() {
    let game = Scratch::new();
    game.write("x.txt", b"x");
    game.write("mods/dlc/pack.rpf", &rpf7(&[("n.txt", b"new")]));
    let (node, origin) = resolve(game.path(), "dlc/pack.rpf/n.txt", None).unwrap();
    assert_eq!(origin, Origin::Mods);
    assert!(matches!(node, Node::ArchiveFile(..)));
}

#[test]
fn a_folder_in_both_trees_is_merged() {
    let game = Scratch::new();
    game.write("data/base.txt", b"b");
    game.write("mods/data/extra.txt", b"e");
    let (node, origin) = resolve(game.path(), "data", None).unwrap();
    assert_eq!(origin, Origin::Merged);
    assert!(node_is_dir(&node));
    let (_, origin) = resolve(game.path(), "DATA", None).unwrap();
    assert_eq!(origin, Origin::Merged);
}

#[test]
fn a_folder_only_in_the_game_is_base() {
    let game = Scratch::new();
    game.write("data/base.txt", b"b");
    game.write("mods/other/extra.txt", b"e");
    let (_, origin) = resolve(game.path(), "data", None).unwrap();
    assert_eq!(origin, Origin::Base);
}

#[test]
fn a_missing_path_is_not_found() {
    let game = Scratch::new();
    game.write("mods/a.txt", b"x");
    let err = resolve(game.path(), "nowhere/at/all", None).err().unwrap();
    assert!(matches!(err, RpfError::NotFound(p) if p == "nowhere/at/all"));
}

#[test]
fn backslashes_separate_virtual_paths_too() {
    let game = Scratch::new();
    game.write("data/base.txt", b"b");
    game.write("mods/data/extra.txt", b"e");
    let (_, origin) = resolve(game.path(), "data\\base.txt", None).unwrap();
    assert_eq!(origin, Origin::Base);
}

#[test]
fn rdr2_files_in_the_replace_folder_win_over_the_archive() {
    let game = rdr2_game();
    game.write("lml/replace/update_4/x64/data/foo.ymt", b"modded");
    let (node, origin) = resolve(game.path(), "update_4.rpf/x64/data/foo.ymt", None).unwrap();
    assert_eq!(origin, Origin::Mods);
    assert!(matches!(node, Node::PlainFile(_)));
}

#[test]
fn rdr2_folders_that_exist_in_both_are_merged() {
    let game = rdr2_game();
    game.write("lml/replace/update_4/x64/data/foo.ymt", b"modded");
    let (_, origin) = resolve(game.path(), "update_4.rpf/x64/data", None).unwrap();
    assert_eq!(origin, Origin::Merged);
    let (_, origin) = resolve(game.path(), "update_4.rpf/x64", None).unwrap();
    assert_eq!(origin, Origin::Merged);
}

#[test]
fn rdr2_files_the_replace_folder_does_not_have_stay_base() {
    let game = rdr2_game();
    game.write("lml/replace/update_4/x64/data/foo.ymt", b"modded");
    let (node, origin) = resolve(game.path(), "update_4.rpf/x64/other.txt", None).unwrap();
    assert_eq!(origin, Origin::Base);
    assert!(matches!(node, Node::ArchiveFile(..)));
}

#[test]
fn rdr2_paths_outside_archives_resolve_in_the_game_folder() {
    let game = rdr2_game();
    game.write("lml/replace/x.txt", b"x");
    game.write("readme.txt", b"hi");
    let (node, origin) = resolve(game.path(), "readme.txt", None).unwrap();
    assert_eq!(origin, Origin::Base);
    assert!(matches!(node, Node::PlainFile(_)));
}
