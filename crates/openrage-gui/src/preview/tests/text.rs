use openrage_app::metadata::{Encoding, Xml};
use openrage_app::texttable::Kind;

use super::support::{item, keys, value};
use crate::browser::ItemKind;
use crate::preview::*;
use crate::util::{kv, note};

#[test]
fn detects_text_and_binary() {
    assert!(render(b"<?xml version=\"1.0\"?>\n<a/>").starts_with("<?xml"));
    assert!(render(&[0u8, 1, 2, 3]).starts_with("00000000  00 01 02 03"));
    let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("hi".encode_utf16().flat_map(|u| u.to_le_bytes())).collect();
    assert!(render(&utf16).starts_with("hi"));
}

#[test]
fn text_gets_four_spaces_for_a_tab_and_a_newline_per_line() {
    assert_eq!(render(b"a\tb\nc"), "a    b\nc\n");
}

#[test]
fn text_beyond_the_line_limit_is_cut_with_a_note() {
    let text = "x\n".repeat(4001);
    let shown = render(text.as_bytes());
    assert_eq!(shown.lines().count(), 4002);
    assert!(shown.ends_with("\n… (preview truncated)"));
    assert!(shown.starts_with("x\nx\n"));
}

#[test]
fn a_short_hex_dump_pads_the_hex_column_and_shows_dots_for_control_bytes() {
    let line = hex_dump(&[0x41, 0x42, 0x43, 0x00]);
    assert_eq!(line, format!("00000000  41 42 43 00 {:38}|ABC.|\n", ""));
}

#[test]
fn a_hex_dump_has_sixteen_bytes_per_line_and_a_gap_after_eight() {
    let data: Vec<u8> = (0..17).collect();
    let dump = hex_dump(&data);
    let lines: Vec<&str> = dump.lines().collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0], "00000000  00 01 02 03 04 05 06 07  08 09 0a 0b 0c 0d 0e 0f  |................|");
    assert!(lines[1].starts_with("00000010  10 "));
    assert!(lines[1].ends_with("|.|"));
}

#[test]
fn a_hex_dump_of_a_large_buffer_counts_the_bytes_left_out() {
    let data = vec![0x20u8; 32 * 1024 + 5];
    let dump = hex_dump(&data);
    assert!(dump.ends_with("… (5 more bytes)"));
    assert_eq!(dump.lines().count(), 2049);
}

#[test]
fn an_empty_hex_dump_is_empty() {
    assert_eq!(hex_dump(&[]), "");
}

#[test]
fn selection_info_shows_type_size_and_a_version() {
    let mut it = item("a.ytd", ItemKind::Resource);
    it.size = 2048;
    it.info = "v171".into();
    assert_eq!(selection_info(&it), vec![kv("Type", "Texture dictionary"), kv("Size", "2.0K"), kv("Version", "v171")]);
}

#[test]
fn selection_info_calls_other_notes_details() {
    let mut it = item("a.txt", ItemKind::File);
    it.size = 12;
    it.info = "text".into();
    assert_eq!(selection_info(&it), vec![kv("Type", "Text"), kv("Size", "12B"), kv("Details", "text")]);
    it.info = "vx".into();
    assert_eq!(value(&selection_info(&it), "Details"), Some("vx"));
}

#[test]
fn selection_info_leaves_out_the_note_of_a_sound_and_an_empty_one() {
    let mut sound = item("s", ItemKind::Sound);
    sound.info = "44100 Hz".into();
    assert_eq!(keys(&selection_info(&sound)), ["Type", "Size"]);
    assert_eq!(keys(&selection_info(&item("a.txt", ItemKind::File))), ["Type", "Size"]);
}

#[test]
fn the_version_note_needs_digits_only() {
    let mut it = item("a.ytd", ItemKind::Resource);
    it.info = "v".into();
    assert_eq!(value(&selection_info(&it), "Version"), Some("v"));
    it.info = "v1a".into();
    assert_eq!(value(&selection_info(&it), "Details"), Some("v1a"));
}

#[test]
fn a_text_table_preview_names_the_format_and_counts_the_entries() {
    let (meta, text) = table_text_preview("name table", Ok(("a\tb\n".into(), 2)));
    assert_eq!(
        meta,
        vec![kv("Format", "name table"), kv("Entries", 2), note("Double-click to open it in the editor.")]
    );
    assert_eq!(text, "a    b\n");
}

#[test]
fn a_long_text_table_is_cut_on_a_character_boundary() {
    let long = "é".repeat(256 * 1024);
    let (meta, text) = table_text_preview("t", Ok((long, 1)));
    assert!(text.ends_with("é\n…\n"));
    assert_eq!(text.len(), 256 * 1024 + 5);
    assert_eq!(meta[2], note("Showing the start; double-click to open all of it in the editor."));
}

#[test]
fn a_failed_text_table_shows_the_error_only() {
    let (meta, text) = table_text_preview("t", Err(anyhow::anyhow!("outer").context("inner")));
    assert_eq!(meta, vec![kv("Error", "inner: outer")]);
    assert_eq!(text, "");
}

#[test]
fn a_text_table_of_a_known_kind_is_converted() {
    let (meta, text) = text_table_preview(Kind::NameTable, b"alpha\0beta\0");
    assert_eq!(value(&meta, "Format"), Some("name table"));
    assert_eq!(value(&meta, "Entries"), Some("2"));
    assert_eq!(text, "alpha\nbeta\n");
}

#[test]
fn a_damaged_text_table_gives_an_error_row() {
    let (meta, text) = text_table_preview(Kind::Gxt2, b"nope");
    assert_eq!(keys(&meta), ["Error"]);
    assert_eq!(text, "");
}

#[test]
fn a_placement_preview_swaps_the_editor_hint_for_the_3d_hint() {
    let input = (vec![kv("Format", "x"), note("Double-click to open it in the editor.")], "body".to_owned());
    let (meta, text) = wpl_preview(input);
    assert_eq!(meta, vec![kv("Format", "x"), note("Double-click to see its objects in 3D.")]);
    assert_eq!(text, "body");
}

fn xml(text: &str, errors: usize) -> Xml {
    Xml { text: text.into(), encoding: Encoding::Pso, root: Some("CMapData".into()), errors: vec!["e".into(); errors] }
}

#[test]
fn metadata_lines_describe_the_encoding_root_and_size() {
    let (meta, text) = metadata_lines(xml("<a/>", 0));
    assert_eq!(
        meta,
        vec![kv("Format", "PSO"), kv("Content", "CMapData"), kv("XML", "4B"), note("Double-click to open it as XML.")]
    );
    assert_eq!(text, "<a/>");
}

#[test]
fn metadata_lines_count_unreadable_parts_and_skip_a_missing_root() {
    let mut x = xml("<a/>", 3);
    x.root = None;
    let (meta, _) = metadata_lines(x);
    assert_eq!(keys(&meta), ["Format", "XML", "Unreadable parts", ""]);
    assert_eq!(value(&meta, "Unreadable parts"), Some("3"));
}

#[test]
fn big_metadata_is_cut_at_the_limit() {
    let (meta, text) = metadata_lines(xml(&"ü".repeat(200 * 1024), 0));
    assert!(text.ends_with("ü\n…\n"));
    assert_eq!(meta.last(), Some(&note("Showing the start; double-click to see all of it.")));
}

#[test]
fn a_texture_dictionary_summary_lists_at_most_eight_names() {
    use super::loading::dictionary;
    let names: Vec<String> = (0..10).map(|i| format!("t{i}")).collect();
    let (meta, body, image) = texture_dict_preview(&dictionary(&names));
    assert_eq!(value(&meta, "Textures"), Some("10"));
    assert_eq!(value(&meta, "Contains"), Some("t0, t1, t2, t3, t4, t5, t6, t7, …"));
    assert_eq!(meta[2], note("The preview shows 10 of them. Double-click to open the dictionary."));
    assert_eq!(body, "");
    assert!(image.is_some());
}
