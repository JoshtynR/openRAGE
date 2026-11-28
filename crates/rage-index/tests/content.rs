//! Turning files into searchable text, and finding the matching line again.

mod common;

use common::{Scratch, gxt2, rpf7};
use rage_index::{content_for, node_text, snippet};
use rage_rpf::vfs;

fn text_of(name: &str, data: &[u8]) -> Option<String> {
    content_for(name, data).map(|(text, _)| text)
}

#[test]
fn text_formats_are_indexed_as_they_are_with_their_identifiers() {
    for name in [
        "a.xml", "a.META", "a.dat", "a.txt", "a.ide", "a.ipl", "a.ugc", "a.json", "a.ini", "a.cfg", "a.csv", "a.lua",
        "a.log",
    ] {
        let (text, words) =
            content_for(name, b"alpha_one beta 12 gamma_two alpha_one").unwrap_or_else(|| panic!("{name}"));
        assert_eq!(text, "alpha_one beta 12 gamma_two alpha_one", "{name}");
        assert_eq!(words, ["alpha_one", "beta", "gamma_two"], "{name}");
    }
}

#[test]
fn other_extensions_and_names_without_one_give_no_text() {
    for name in ["a.ydr", "a.bin", "a", "", "txt", "a.txt.bin"] {
        assert!(content_for(name, b"plain words").is_none(), "{name:?}");
    }
}

#[test]
fn binary_data_in_a_text_file_gives_no_text() {
    assert!(content_for("a.txt", &[0, 1, 2, 3]).is_none());
    assert!(content_for("a.txt", b"").is_none());
}

#[test]
fn utf16_text_with_a_byte_order_mark_is_decoded() {
    let mut data = vec![0xFF, 0xFE];
    data.extend("hello wide".encode_utf16().flat_map(u16::to_le_bytes));
    assert_eq!(text_of("a.txt", &data).as_deref(), Some("hello wide"));
}

#[test]
fn a_name_table_has_one_name_per_nul() {
    let (text, words) = content_for("names.NameTable", b"one\0\0two\0three").unwrap();
    assert_eq!(text, "one\ntwo\nthree");
    assert_eq!(words, ["one", "two", "three"]);
    assert!(content_for("a.nametable", b"").is_none());
    assert!(content_for("a.nametable", b"\0\0\0").is_none());
}

#[test]
fn string_tables_give_one_line_per_label_and_no_dictionary() {
    let (text, words) = content_for("global.GXT2", &gxt2(&[(0xB779_A091, "Adder"), (1, "Hello world")])).unwrap();
    assert_eq!(text, "0xB779A091 Adder\n0x00000001 Hello world\n");
    assert!(words.is_empty());
    assert_eq!(text_of("empty.gxt2", &gxt2(&[])).as_deref(), Some(""));
}

#[test]
fn damaged_string_tables_give_no_text() {
    let good = gxt2(&[(1, "x")]);
    assert!(content_for("a.gxt2", &good[..7]).is_none());
    let mut wrong_magic = good.clone();
    wrong_magic[0] = b'X';
    assert!(content_for("a.gxt2", &wrong_magic).is_none());
    let mut too_many = good.clone();
    too_many[4..8].copy_from_slice(&1000u32.to_le_bytes());
    assert!(content_for("a.gxt2", &too_many).is_none());
    let mut huge = good.clone();
    huge[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(content_for("a.gxt2", &huge).is_none());
}

#[test]
fn a_label_whose_text_lies_outside_the_file_is_skipped() {
    let mut data = gxt2(&[(1, "kept"), (2, "lost")]);
    data[20..24].copy_from_slice(&0xFFFF_0000u32.to_le_bytes());
    assert_eq!(text_of("a.gxt2", &data).as_deref(), Some("0x00000001 kept\n"));
}

fn gxt(table: &[u8; 8], strings: &[(u32, &str)]) -> Vec<u8> {
    let mut keys = Vec::new();
    let mut data = Vec::new();
    for (hash, text) in strings {
        keys.extend((data.len() as u32).to_le_bytes());
        keys.extend(hash.to_le_bytes());
        data.extend(text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    }
    let mut out = vec![4, 0, 16, 0];
    out.extend(b"TABL");
    out.extend(12u32.to_le_bytes());
    out.extend(table);
    let at = if table.starts_with(b"MAIN") { 24 } else { 16 };
    out.extend((at as u32).to_le_bytes());
    if !table.starts_with(b"MAIN") {
        out.extend(table);
    }
    out.extend(b"TKEY");
    out.extend((keys.len() as u32).to_le_bytes());
    out.extend(keys);
    out.extend(b"TDAT");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out
}

#[test]
fn gta4_text_tables_list_their_strings_in_utf16() {
    let data = gxt(b"MAIN\0\0\0\0", &[(0x22197, "HOME"), (5, "Gr\u{fc}n")]);
    assert_eq!(text_of("american.gxt", &data).as_deref(), Some("0x00022197 HOME\n0x00000005 Gr\u{fc}n\n"));
}

#[test]
fn damaged_gta4_text_tables_give_no_text() {
    let good = gxt(b"MAIN\0\0\0\0", &[(1, "x")]);
    assert!(content_for("a.gxt", &good[..11]).is_none());
    let mut wrong = good.clone();
    wrong[4] = b'X';
    assert!(content_for("a.gxt", &wrong).is_none());
    let mut no_keys = good.clone();
    no_keys[24] = b'X';
    assert!(content_for("a.gxt", &no_keys).is_none());
}

#[test]
fn a_snippet_is_the_line_with_the_most_terms() {
    let text = "first line\nthe quick brown fox\nbrown only\nthe quick brown fox again";
    assert_eq!(snippet(text, "quick fox").as_deref(), Some("the quick brown fox"));
    assert_eq!(snippet(text, "BROWN").as_deref(), Some("the quick brown fox"));
    assert_eq!(snippet(text, "\"first\"").as_deref(), Some("first line"));
    assert_eq!(snippet(text, "absent"), None);
    assert_eq!(snippet(text, ""), None);
    assert_eq!(snippet("", "x"), None);
}

#[test]
fn a_snippet_is_trimmed_and_cut_at_two_hundred_characters() {
    let long = format!("   {}   ", "w".repeat(300));
    let cut = snippet(&long, "www").unwrap();
    assert_eq!(cut.chars().count(), 201);
    assert!(cut.ends_with('\u{2026}'));
    assert_eq!(snippet("  short  ", "short").as_deref(), Some("short"));
    let exact = "e".repeat(200);
    assert_eq!(snippet(&exact, "e").unwrap(), exact);
}

#[test]
fn a_snippet_finds_a_hash_in_the_form_metadata_uses_for_unknown_names() {
    let text = "<a>\n <hash_B779A091/>\n</a>";
    assert_eq!(snippet(text, "0xb779a091").as_deref(), Some("<hash_B779A091/>"));
    assert_eq!(snippet(text, "Adder").as_deref(), Some("<hash_B779A091/>"));
    assert_eq!(snippet(text, "0x1234"), None);
}

#[test]
fn the_text_of_a_node_is_read_back_from_its_archive_or_disk() {
    let s = Scratch::new();
    s.write(
        "a.rpf",
        &rpf7(&[("dir/t.txt", b"in archive"), ("dir/m.ydr", b"binary"), ("g.gxt2", &gxt2(&[(2, "label")]))]),
    );
    s.write("loose.txt", b"on disk");
    s.write("loose.bin", b"binary on disk");
    let game = s.game();
    let text = |vpath: &str| node_text(&vfs::resolve(&game, vpath, None).unwrap());
    assert_eq!(text("a.rpf/dir/t.txt").as_deref(), Some("in archive"));
    assert_eq!(text("a.rpf/g.gxt2").as_deref(), Some("0x00000002 label\n"));
    assert_eq!(text("a.rpf/dir/m.ydr"), None);
    assert_eq!(text("loose.txt").as_deref(), Some("on disk"));
    assert_eq!(text("loose.bin"), None);
    assert_eq!(text("a.rpf/dir"), None, "a folder has no text");
    assert_eq!(text(""), None);
}
