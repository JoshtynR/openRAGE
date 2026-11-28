use std::sync::Arc;

use rage_formats::texture::{Dimension, Format, Texture};
use rage_formats::ytd::{Layout, Stored, TextureDictionary};

use super::support::{keys, open_archive, value};
use crate::preview::*;
use crate::test_env::Scratch;
use crate::util::{kv, note};

pub(super) fn texture(name: &str, size: u32, format: Format) -> Texture {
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
    let n = t.expected_size().unwrap_or(0);
    let pixel = [10, 20, 30, 255];
    Texture { data: pixel.iter().cycle().take(n).copied().collect(), ..t }
}

pub(super) fn dictionary(names: &[String]) -> TextureDictionary {
    let textures: Vec<Texture> = names.iter().map(|n| texture(n, 8, Format::B8G8R8A8_UNORM)).collect();
    let layout = Layout::Legacy;
    let mut root = vec![0u8; 64];
    root[8] = 1;
    TextureDictionary {
        stored: textures.iter().map(|_| Stored { template: vec![0; layout.texture_size()], data_ptr: 0 }).collect(),
        textures,
        errors: Vec::new(),
        layout,
        version: 13,
        root,
    }
}

#[test]
fn texture_info_lists_size_format_levels_usage_and_data() {
    let t = texture("a", 4, Format::B8G8R8A8_UNORM);
    assert_eq!(
        texture_info(&t),
        vec![
            kv("Dimensions", "4 × 4"),
            kv("Format", "B8G8R8A8"),
            kv("Mip levels", 1),
            kv("Usage", "diffuse"),
            kv("Data", "64B"),
        ]
    );
}

#[test]
fn a_texture_image_is_converted_to_rgba() {
    let (w, h, rgba) = texture_image(&texture("a", 2, Format::B8G8R8A8_UNORM)).expect("decodable");
    assert_eq!((w, h), (2, 2));
    assert_eq!(rgba, [30, 20, 10, 255].repeat(4));
}

#[test]
fn a_texture_without_decoder_has_no_image() {
    let mut t = texture("a", 2, Format::B8G8R8A8_UNORM);
    t.format = Format(9999);
    assert!(texture_image(&t).is_none());
}

#[test]
fn a_sheet_without_textures_is_none() {
    assert!(texture_sheet(&[]).is_none());
}

#[test]
fn a_sheet_of_one_texture_is_that_texture() {
    let t = texture("a", 2, Format::B8G8R8A8_UNORM);
    assert_eq!(texture_sheet(std::slice::from_ref(&t)), texture_image(&t));
}

#[test]
fn a_sheet_places_two_textures_side_by_side_in_192_pixel_cells() {
    let textures = [texture("a", 8, Format::B8G8R8A8_UNORM), texture("b", 8, Format::B8G8R8A8_UNORM)];
    let (w, h, px) = texture_sheet(&textures).expect("a sheet");
    assert_eq!((w, h), (2 * 192 + 8, 192));
    let at = |x: usize, y: usize| &px[(y * w as usize + x) * 4..][..4];
    assert_eq!(at(0, 0), [0, 0, 0, 0]);
    assert_eq!(at(92, 92), [30, 20, 10, 255]);
    assert_eq!(at(99, 99), [30, 20, 10, 255]);
    assert_eq!(at(100, 92), [0, 0, 0, 0]);
    assert_eq!(at(192 + 8 + 92, 92), [30, 20, 10, 255]);
}

#[test]
fn a_sheet_has_a_square_grid_for_four_textures_and_shows_at_most_sixteen() {
    let one = texture("a", 4, Format::B8G8R8A8_UNORM);
    let four = vec![one.clone(); 4];
    let sheet = texture_sheet(&four).expect("a sheet");
    assert_eq!((sheet.0, sheet.1), (392, 392));
    let many = vec![one; 40];
    let sheet = texture_sheet(&many).expect("a sheet");
    assert_eq!((sheet.0, sheet.1), (4 * 192 + 3 * 8, 4 * 192 + 3 * 8));
}

#[test]
fn undecodable_textures_are_left_out_of_a_sheet() {
    let mut bad = texture("bad", 4, Format::B8G8R8A8_UNORM);
    bad.format = Format(9999);
    assert!(texture_sheet(&[bad.clone(), bad.clone()]).is_none());
    let good = texture("good", 4, Format::B8G8R8A8_UNORM);
    assert_eq!(texture_sheet(&[bad, good.clone()]), texture_image(&good));
}

#[test]
fn a_loaded_texture_shows_its_facts_and_image() {
    let dict = Arc::new(dictionary(&["a".into(), "b".into()]));
    let (meta, body, image) = load_preview(PreviewSource::Texture(dict, 1), None);
    assert_eq!(value(&meta, "Dimensions"), Some("8 × 8"));
    assert_eq!(body, "");
    assert_eq!(image.map(|i| (i.0, i.1)), Some((8, 8)));
}

#[test]
fn a_texture_without_decoder_says_so() {
    let mut dict = dictionary(&["a".into()]);
    dict.textures[0].format = Format(9999);
    let (meta, _, image) = load_preview(PreviewSource::Texture(Arc::new(dict), 0), None);
    assert!(image.is_none());
    assert_eq!(meta.last(), Some(&note("No preview decoder for this format (DDS export works).")));
}

#[test]
fn a_texture_index_out_of_range_shows_nothing() {
    let dict = Arc::new(dictionary(&["a".into()]));
    let (meta, body, image) = load_preview(PreviewSource::Texture(dict, 5), None);
    assert!(meta.is_empty() && body.is_empty() && image.is_none());
    assert_eq!(load_preview_text(PreviewSource::Texture(Arc::new(dictionary(&[])), 0), None), (vec![], String::new()));
}

#[test]
fn a_texture_dictionary_in_an_archive_is_previewed_with_a_sheet() {
    let dir = Scratch::new("preview-ytd");
    let bytes = rage_formats::ytd_write::rebuild(&dictionary(&["alpha".into(), "beta".into()])).expect("rebuilt");
    let mut writer = rage_rpf::ArchiveWriter::new();
    writer.add_resource_file("tex/test.ytd", bytes).expect("added");
    let path = dir.write("a.rpf", &writer.build().expect("built"));
    let rpf = Arc::new(rage_rpf::Rpf7::open(&path, None).expect("opens"));
    let id = rpf.find_child(rpf.find_child(0, "tex").expect("folder"), "test.ytd").expect("file");

    let (meta, body, image) = load_preview(PreviewSource::Entry(Arc::clone(&rpf), id), None);
    assert_eq!(value(&meta, "Textures"), Some("2"));
    assert_eq!(value(&meta, "Contains"), Some("alpha, beta"));
    assert_eq!(body, "");
    assert_eq!(image.map(|i| (i.0, i.1)), Some((392, 192)));

    let (meta, body) = load_preview_text(PreviewSource::Entry(rpf, id), None);
    assert_eq!(value(&meta, "Resource version"), Some("13"));
    assert!(body.starts_with("00000000  "));
}

#[test]
fn a_plain_text_file_on_disk_is_rendered() {
    let dir = Scratch::new("preview-disk-text");
    let path = dir.write("a.txt", b"line one\n\tline two\n");
    let (meta, body) = load_preview_text(PreviewSource::DiskFile(path), None);
    assert!(meta.is_empty());
    assert_eq!(body, "line one\n    line two\n");
}

#[test]
fn a_binary_file_on_disk_is_a_hex_dump() {
    let dir = Scratch::new("preview-disk-bin");
    let path = dir.write("a.bin", &[0, 1, 2, 3]);
    let (_, body) = load_preview_text(PreviewSource::DiskFile(path), None);
    assert!(body.starts_with("00000000  00 01 02 03"));
}

#[test]
fn a_missing_file_on_disk_gives_an_error_row() {
    let dir = Scratch::new("preview-disk-missing");
    let (meta, body) = load_preview_text(PreviewSource::DiskFile(dir.path().join("gone.txt")), None);
    assert_eq!(keys(&meta), ["Error"]);
    assert_eq!(body, "");
}

#[test]
fn a_metadata_file_on_disk_is_shown_as_xml() {
    let dir = Scratch::new("preview-disk-meta");
    let path = dir.write("scene.ymap", b"<?xml version=\"1.0\"?>\n<CMapData/>\n");
    let (meta, body) = load_preview_text(PreviewSource::DiskFile(path), None);
    assert_eq!(value(&meta, "Format"), Some("XML text"));
    assert_eq!(meta.last(), Some(&note("Double-click to open it as XML.")));
    assert!(body.starts_with("<?xml"));
}

#[test]
fn a_metadata_file_of_unknown_encoding_gives_an_error_row() {
    let dir = Scratch::new("preview-disk-badmeta");
    let path = dir.write("scene.ymap", b"\x01\x02\x03");
    let (meta, body) = load_preview_text(PreviewSource::DiskFile(path), None);
    assert_eq!(meta, vec![kv("Error", "unknown metadata encoding")]);
    assert_eq!(body, "");
}

#[test]
fn a_name_table_on_disk_is_converted_to_text() {
    let dir = Scratch::new("preview-disk-names");
    let path = dir.write("x.nametable", b"one\0two\0");
    let (meta, body) = load_preview_text(PreviewSource::DiskFile(path), None);
    assert_eq!(value(&meta, "Entries"), Some("2"));
    assert_eq!(body, "one\ntwo\n");
}

#[test]
fn an_unreadable_text_table_on_disk_gives_an_error_row() {
    let dir = Scratch::new("preview-disk-nogxt");
    let (meta, _) = load_preview_text(PreviewSource::DiskFile(dir.path().join("none.gxt2")), None);
    assert_eq!(keys(&meta), ["Error"]);
}

#[test]
fn a_damaged_placement_file_on_disk_gives_an_error_row() {
    let dir = Scratch::new("preview-disk-wpl");
    let path = dir.write("x.wpl", b"\x00\x01");
    let (meta, body) = load_preview_text(PreviewSource::DiskFile(path), None);
    assert_eq!(keys(&meta), ["Error"]);
    assert_eq!(body, "");
}

#[test]
fn a_search_hit_resolves_a_loose_file_in_the_game_folder() {
    let dir = Scratch::new("preview-virtual-plain");
    dir.write("readme.txt", b"loose readme\n");
    let source =
        PreviewSource::Virtual { game_dir: dir.path().into(), vpath: "readme.txt".into(), query: None, overlay: false };
    assert_eq!(load_preview_text(source, None), (vec![], "loose readme\n".to_owned()));
}

#[test]
fn a_search_hit_resolves_a_file_inside_an_archive() {
    let dir = Scratch::new("preview-virtual-rpf");
    open_archive(&dir, "common.rpf", &[("data/hello.txt", b"hello\n")]);
    let source = PreviewSource::Virtual {
        game_dir: dir.path().into(),
        vpath: "common.rpf/data/hello.txt".into(),
        query: None,
        overlay: false,
    };
    let (meta, body) = load_preview_text(source, None);
    assert_eq!(body, "hello\n");
    assert!(meta.is_empty());
}

#[test]
fn a_text_search_hit_puts_the_matching_line_first() {
    let dir = Scratch::new("preview-virtual-match");
    dir.write("notes.txt", b"alpha\nneedle in a line\nomega\n");
    let source = PreviewSource::Virtual {
        game_dir: dir.path().into(),
        vpath: "notes.txt".into(),
        query: Some("NEEDLE".into()),
        overlay: false,
    };
    let (meta, body) = load_preview_text(source, None);
    assert_eq!(meta, vec![kv("Match", "needle in a line")]);
    assert_eq!(body, "alpha\nneedle in a line\nomega\n");
}

#[test]
fn a_search_hit_without_a_matching_line_has_no_match_row() {
    let dir = Scratch::new("preview-virtual-nomatch");
    dir.write("notes.txt", b"alpha\n");
    let source = PreviewSource::Virtual {
        game_dir: dir.path().into(),
        vpath: "notes.txt".into(),
        query: Some("zzz".into()),
        overlay: false,
    };
    assert_eq!(load_preview_text(source, None), (vec![], "alpha\n".to_owned()));
}

#[test]
fn a_search_hit_that_is_gone_gives_an_error_row() {
    let dir = Scratch::new("preview-virtual-gone");
    let source =
        PreviewSource::Virtual { game_dir: dir.path().into(), vpath: "nope.txt".into(), query: None, overlay: false };
    let (meta, body) = load_preview_text(source, None);
    assert_eq!(keys(&meta), ["Error"]);
    assert_eq!(body, "");
}

#[test]
fn a_folder_hit_has_nothing_to_preview() {
    let dir = Scratch::new("preview-virtual-dir");
    dir.write("sub/x.txt", b"x");
    let source =
        PreviewSource::Virtual { game_dir: dir.path().into(), vpath: "sub".into(), query: None, overlay: false };
    assert_eq!(load_preview_text(source, None), (vec![], String::new()));
}

#[test]
fn the_root_of_an_archive_hit_shows_the_archive_facts() {
    let dir = Scratch::new("preview-virtual-root");
    open_archive(&dir, "common.rpf", &[("a/b.txt", b"b"), ("c.txt", b"c")]);
    let source =
        PreviewSource::Virtual { game_dir: dir.path().into(), vpath: "common.rpf".into(), query: None, overlay: false };
    let (meta, body) = load_preview_text(source, None);
    assert_eq!(value(&meta, "Format"), Some("RPF7"));
    assert_eq!(value(&meta, "Files"), Some("2"));
    assert_eq!(body, "");
}

#[test]
fn a_placement_file_on_disk_is_shown_as_text_with_the_3d_hint() {
    let dir = Scratch::new("preview-disk-wpl-ok");
    let path = dir.write("x.wpl", &super::support::wpl_bytes());
    let (meta, body) = load_preview_text(PreviewSource::DiskFile(path), None);
    assert_eq!(value(&meta, "Format"), Some("GTA IV placement file"));
    assert_eq!(value(&meta, "Entries"), Some("1"));
    assert_eq!(meta.last(), Some(&note("Double-click to see its objects in 3D.")));
    assert!(body.contains("inst\n1.0, 2.0, 3.0, 0.0, 0.0, 0.0, 1.0, 0x12345678, 0, -1, 0, 0\nend\n"), "{body}");
}
