use std::path::Path;
use std::sync::Arc;

use rage_rpf::{ArchiveWriter, Gta4Archive, Rpf7};

use super::loading::dictionary;
use super::support::{keys, open_archive, value, write_img};
use crate::preview::*;
use crate::test_env::Scratch;
use crate::util::{kv, note};

fn entry(rpf: &Rpf7, path: &str) -> rage_rpf::EntryId {
    path.split('/').fold(Rpf7::ROOT, |dir, name| rpf.find_child(dir, name).expect("entry exists"))
}

fn preview_entry(rpf: &Arc<Rpf7>, path: &str) -> (crate::util::Meta, String) {
    load_preview_text(PreviewSource::Entry(Arc::clone(rpf), entry(rpf, path)), None)
}

#[test]
fn archive_info_counts_folders_files_resources_and_nested_archives() {
    let dir = Scratch::new("archives-info");
    let ytd = rage_formats::ytd_write::rebuild(&dictionary(&["a".into()])).expect("rebuilt");
    let mut writer = ArchiveWriter::new();
    writer.add_file("a/one.txt", b"1".to_vec()).expect("added");
    writer.add_file("two.txt", b"2".to_vec()).expect("added");
    writer.add_resource_file("tex.ytd", ytd).expect("added");
    let mut inner = ArchiveWriter::new();
    inner.add_file("x.txt", b"x".to_vec()).expect("added");
    writer.add_file("inner.rpf", inner.build().expect("built")).expect("added");
    let path = dir.write("a.rpf", &writer.build().expect("built"));
    let rpf = Rpf7::open(&path, None).expect("opens");
    assert_eq!(
        archive_info(&rpf),
        vec![
            kv("Format", "RPF7"),
            kv("Encryption", "Open"),
            kv("Folders", 2),
            kv("Files", 2),
            kv("Resources", 1),
            kv("Nested archives", 1),
        ]
    );
}

#[test]
fn a_text_file_in_an_archive_is_rendered() {
    let dir = Scratch::new("archives-text");
    let (_, rpf) = open_archive(&dir, "a.rpf", &[("data/hello.txt", b"hello\tworld\n")]);
    let (meta, body) = preview_entry(&rpf, "data/hello.txt");
    assert_eq!(body, "hello    world\n");
    assert!(!keys(&meta).contains(&"Encrypted"));
}

#[test]
fn a_nested_archive_shows_its_facts() {
    let dir = Scratch::new("archives-nested");
    let mut inner = ArchiveWriter::new();
    inner.add_file("x.txt", b"x".to_vec()).expect("added");
    let inner = inner.build().expect("built");
    let (_, rpf) = open_archive(&dir, "a.rpf", &[("inner.rpf", &inner)]);
    let (meta, body) = preview_entry(&rpf, "inner.rpf");
    assert_eq!(value(&meta, "Format"), Some("RPF7"));
    assert_eq!(value(&meta, "Files"), Some("1"));
    assert_eq!(body, "");
}

#[test]
fn a_folder_entry_has_nothing_to_preview() {
    let dir = Scratch::new("archives-folder");
    let (_, rpf) = open_archive(&dir, "a.rpf", &[("data/hello.txt", b"hi")]);
    assert_eq!(preview_entry(&rpf, "data"), (vec![], String::new()));
}

#[test]
fn a_text_table_in_an_archive_is_converted() {
    let dir = Scratch::new("archives-table");
    let (_, rpf) = open_archive(&dir, "a.rpf", &[("t/names.nametable", b"a\0b\0c\0")]);
    let (meta, body) = preview_entry(&rpf, "t/names.nametable");
    assert_eq!(value(&meta, "Format"), Some("name table"));
    assert_eq!(value(&meta, "Entries"), Some("3"));
    assert_eq!(body, "a\nb\nc\n");
}

#[test]
fn metadata_in_an_archive_is_shown_as_xml() {
    let dir = Scratch::new("archives-meta");
    let (_, rpf) = open_archive(&dir, "a.rpf", &[("m/scene.ymap", b"<CMapData>\n</CMapData>\n")]);
    let (meta, body) = preview_entry(&rpf, "m/scene.ymap");
    assert_eq!(value(&meta, "Format"), Some("XML text"));
    assert!(body.starts_with("<CMapData>"));
    let id = entry(&rpf, "m/scene.ymap");
    let (meta, body) = metadata_preview(&rpf, id).expect("metadata");
    assert_eq!(value(&meta, "XML"), Some("23B"));
    assert!(body.ends_with("</CMapData>\n"));
}

#[test]
fn metadata_that_cannot_be_read_falls_back_to_the_plain_preview() {
    let dir = Scratch::new("archives-badmeta");
    let (_, rpf) = open_archive(&dir, "a.rpf", &[("m/scene.ymap", b"just words\n")]);
    let id = entry(&rpf, "m/scene.ymap");
    assert!(metadata_preview(&rpf, id).is_none());
    assert_eq!(preview_entry(&rpf, "m/scene.ymap").1, "just words\n");
}

#[test]
fn a_resource_shows_its_version_sizes_and_a_hex_dump_of_its_pages() {
    let dir = Scratch::new("archives-resource");
    let ytd = rage_formats::ytd_write::rebuild(&dictionary(&["a".into()])).expect("rebuilt");
    let mut writer = ArchiveWriter::new();
    writer.add_resource_file("m/thing.ydr", ytd).expect("added");
    let path = dir.write("a.rpf", &writer.build().expect("built"));
    let rpf = Arc::new(Rpf7::open(&path, None).expect("opens"));
    let (meta, body) = preview_entry(&rpf, "m/thing.ydr");
    assert_eq!(keys(&meta), ["Resource version", "Stored", "System pages", "Graphics pages"]);
    assert_eq!(value(&meta, "Resource version"), Some("13"));
    assert!(body.starts_with("00000000  "));
}

#[test]
fn a_script_that_is_not_a_script_is_not_special() {
    let dir = Scratch::new("archives-ysc");
    let (_, rpf) = open_archive(&dir, "a.rpf", &[("s/main.ysc", b"plain words\n")]);
    let id = entry(&rpf, "s/main.ysc");
    assert!(script_preview(&rpf, id).is_none());
}

fn gta4_archive(dir: &Scratch) -> Gta4Archive {
    let path = write_img(
        dir,
        "game.img",
        &[("hello.txt", b"hi there\n"), ("placement.wpl", b"\x00\x01\x02"), ("main.sco", b"\x00\x01\x02")],
    );
    Gta4Archive::open_default(&path).expect("image opens")
}

#[test]
fn a_gta4_archive_shows_its_format_encryption_and_counts() {
    let dir = Scratch::new("archives-gta4-info");
    let a = gta4_archive(&dir);
    let meta = gta4_archive_info(&a);
    assert_eq!(value(&meta, "Archive"), Some("game.img"));
    assert_eq!(value(&meta, "Encryption"), Some("none"));
    assert_eq!(value(&meta, "Files"), Some("3"));
    assert_eq!(value(&meta, "Resources"), Some("0"));
    assert!(value(&meta, "Format").is_some_and(|f| f.ends_with(" (GTA IV)")));
    assert_eq!(value(&meta, "Folders"), None);
}

#[test]
fn a_text_file_in_a_gta4_archive_is_rendered() {
    let dir = Scratch::new("archives-gta4-text");
    let a = gta4_archive(&dir);
    let id = a.find_child(Gta4Archive::ROOT, "hello.txt").expect("entry");
    assert_eq!(gta4_preview(&a, id), (vec![], "hi there\n".to_owned()));
}

#[test]
fn a_damaged_script_in_a_gta4_archive_gives_an_error_row_and_no_strings() {
    let dir = Scratch::new("archives-gta4-sco");
    let a = gta4_archive(&dir);
    let id = a.find_child(Gta4Archive::ROOT, "main.sco").expect("entry");
    assert_eq!(gta4_preview(&a, id), (vec![kv("Error", "not a GTA IV script")], String::new()));
}

#[test]
fn a_damaged_placement_file_in_a_gta4_archive_gives_an_error_and_the_3d_hint() {
    let dir = Scratch::new("archives-gta4-wpl");
    let a = gta4_archive(&dir);
    let id = a.find_child(Gta4Archive::ROOT, "placement.wpl").expect("entry");
    let (meta, body) = gta4_preview(&a, id);
    assert_eq!(keys(&meta), ["Error", ""]);
    assert_eq!(meta[1], note("Double-click to see its objects in 3D."));
    assert_eq!(body, "");
}

#[test]
fn gta4_files_are_previewed_through_the_source_enum_too() {
    let dir = Scratch::new("archives-gta4-source");
    let a = Arc::new(gta4_archive(&dir));
    let id = a.find_child(Gta4Archive::ROOT, "hello.txt").expect("entry");
    let (_, body) = load_preview_text(PreviewSource::Gta4(Arc::clone(&a), id), None);
    assert_eq!(body, "hi there\n");
    let (_, body, image) = load_preview(PreviewSource::Gta4(a, id), None);
    assert_eq!(body, "hi there\n");
    assert!(image.is_none());
}

fn disk_archive(path: &Path) -> (crate::util::Meta, String) {
    load_preview_text(PreviewSource::DiskArchive(path.to_path_buf()), None)
}

#[test]
fn an_rpf7_file_on_disk_shows_the_archive_facts() {
    let dir = Scratch::new("archives-disk-rpf7");
    let (path, _) = open_archive(&dir, "a.rpf", &[("x.txt", b"x")]);
    let (meta, body) = disk_archive(&path);
    assert_eq!(value(&meta, "Format"), Some("RPF7"));
    assert_eq!(value(&meta, "Files"), Some("1"));
    assert_eq!(body, "");
}

#[test]
fn a_gta4_image_on_disk_shows_the_gta4_facts() {
    let dir = Scratch::new("archives-disk-img");
    let path = write_img(&dir, "game.img", &[("hello.txt", b"hi")]);
    let (meta, _) = disk_archive(&path);
    assert_eq!(value(&meta, "Archive"), Some("game.img"));
    assert_eq!(value(&meta, "Files"), Some("1"));
}

#[test]
fn an_archive_file_with_a_bad_header_gives_an_error_row() {
    let dir = Scratch::new("archives-disk-bad");
    let path = dir.write("broken.rpf", b"not an archive at all, just some bytes");
    let (meta, body) = disk_archive(&path);
    assert_eq!(keys(&meta), ["Error"]);
    assert_eq!(body, "");
}

#[test]
fn a_damaged_texture_pool_gives_an_error_row() {
    let dir = Scratch::new("archives-disk-pool");
    let path = dir.write("pool.ttpf", b"not a pool");
    let (meta, body) = disk_archive(&path);
    assert_eq!(keys(&meta), ["Error"]);
    assert_eq!(body, "");
}

#[test]
fn a_placement_file_in_a_gta4_archive_is_shown_as_text() {
    let dir = Scratch::new("archives-gta4-wpl-ok");
    let path = write_img(&dir, "game.img", &[("placement.wpl", &super::support::wpl_bytes())]);
    let a = Gta4Archive::open_default(&path).expect("image opens");
    let id = a.find_child(Gta4Archive::ROOT, "placement.wpl").expect("entry");
    let (meta, body) = gta4_preview(&a, id);
    assert_eq!(value(&meta, "Entries"), Some("1"));
    assert!(body.starts_with("# GTA IV placement file, version 3\n"));
}
