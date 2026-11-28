use super::support::{entry, info, lines, meta, nm, ptr, put};
use super::*;

fn map_meta(table: bool, pairs: Vec<u8>, header: &[u8]) -> Meta {
    let mut d = vec![0; 0x20];
    put(&mut d, 0, header);
    let (kind, key) = if table { (ty::HASH_TABLE, 1 << 16) } else { (ty::MAP, 1) };
    let entries =
        vec![entry("tkey", 0x18, ty::USHORT, 0), entry("tvalue", 0x1A, ty::UINT, 0), entry("tmap", 0, kind, key)];
    meta(vec![("TS", info(entries))], vec![("TS", d), ("Map", pairs)])
}

#[test]
fn a_map_lists_its_pairs() {
    let mut header = Vec::new();
    header.extend_from_slice(&1u64.to_le_bytes());
    header.extend_from_slice(&ptr(2, 0).to_le_bytes());
    header.extend_from_slice(&2u16.to_le_bytes());
    let mut pairs = vec![0u8; 32];
    put(&mut pairs, 0, &7u32.to_le_bytes());
    put(&mut pairs, 8, &70u32.to_le_bytes());
    put(&mut pairs, 16, &8u32.to_le_bytes());
    put(&mut pairs, 24, &80u32.to_le_bytes());
    let m = map_meta(false, pairs, &header);
    assert_eq!(
        m.to_xml().0,
        lines(&[
            "<TS>",
            " <tkey value=\"0\" />",
            " <tvalue value=\"0\" />",
            " <tmap>",
            "  <Item key=\"7\">",
            "   <Value value=\"70\" />",
            "  </Item>",
            "  <Item key=\"8\">",
            "   <Value value=\"80\" />",
            "  </Item>",
            " </tmap>",
            "</TS>",
        ])
    );
}

#[test]
fn an_empty_map_is_an_empty_element() {
    let m = map_meta(false, vec![], &[0; 24]);
    assert_eq!(
        m.to_xml().0,
        lines(&["<TS>", " <tkey value=\"0\" />", " <tvalue value=\"0\" />", " <tmap />", "</TS>"])
    );
}

#[test]
fn a_map_pair_beyond_its_block_ends_the_map() {
    let mut header = Vec::new();
    header.extend_from_slice(&1u64.to_le_bytes());
    header.extend_from_slice(&ptr(2, 0).to_le_bytes());
    header.extend_from_slice(&2u16.to_le_bytes());
    let m = map_meta(false, vec![0; 16], &header);
    let (xml, errors) = m.to_xml();
    assert_eq!(errors, ["map pair 1 beyond its block"]);
    assert!(xml.contains("<Item key=\"0\">"));
}

#[test]
fn a_map_with_bad_type_indices_or_block_is_an_error() {
    let mut header = vec![0u8; 24];
    put(&mut header, 8, &ptr(2, 0).to_le_bytes());
    put(&mut header, 16, &1u16.to_le_bytes());
    let mut m = map_meta(false, vec![0; 16], &header);
    m.structs.values_mut().next().unwrap().entries[2].key = 9 << 16 | 1;
    assert_eq!(m.to_xml().1, ["tmap: map key type not found"]);
    m.structs.values_mut().next().unwrap().entries[2].key = 1 << 16 | 9;
    assert_eq!(m.to_xml().1, ["tmap: map value type not found"]);
    let mut m = map_meta(false, vec![0; 16], &header);
    m.blocks.pop();
    assert_eq!(m.to_xml().1, ["tmap: map block 2 not found"]);
}

#[test]
fn a_hash_table_lists_the_used_places_of_its_groups() {
    let mut header = Vec::new();
    header.extend_from_slice(&1u32.to_le_bytes());
    header.extend_from_slice(&2u32.to_le_bytes());
    header.extend_from_slice(&ptr(2, 0).to_le_bytes());
    let mut pairs = vec![0x80u8; 16];
    pairs[0] = 0;
    pairs[3] = 1;
    pairs.resize(16 + 16 * 16, 0);
    put(&mut pairs, 16, &10u32.to_le_bytes());
    put(&mut pairs, 24, &100u32.to_le_bytes());
    put(&mut pairs, 16 + 3 * 16, &30u32.to_le_bytes());
    put(&mut pairs, 16 + 3 * 16 + 8, &300u32.to_le_bytes());
    let m = map_meta(true, pairs, &header);
    assert_eq!(
        m.to_xml().0,
        lines(&[
            "<TS>",
            " <tkey value=\"0\" />",
            " <tvalue value=\"0\" />",
            " <tmap>",
            "  <Item key=\"10\">",
            "   <Value value=\"100\" />",
            "  </Item>",
            "  <Item key=\"30\">",
            "   <Value value=\"300\" />",
            "  </Item>",
            " </tmap>",
            "</TS>",
        ])
    );
    let mut wrong = header.clone();
    put(&mut wrong, 4, &3u32.to_le_bytes());
    let m = map_meta(true, m.blocks[1].data.clone(), &wrong);
    assert_eq!(m.to_xml().1, ["tmap: 2 places used, the table names 3"]);
}

#[test]
fn hash_table_pairs_checks_its_bounds() {
    let block = Block { name: 0, data: vec![0; 16 + 16 * 8] };
    assert_eq!(hash_table_pairs(&block, 0, 1, 8).unwrap().len(), 16);
    assert_eq!(hash_table_pairs(&block, 0, 2, 8), Err("hash table beyond its block".to_owned()));
    assert_eq!(hash_table_pairs(&block, usize::MAX, 1, 8), Err("hash table beyond its block".to_owned()));
    assert_eq!(hash_table_pairs(&block, 0, usize::MAX, 8), Err("hash table beyond its block".to_owned()));
    assert_eq!(hash_table_pairs(&block, 0, 0, 8).unwrap(), Vec::<usize>::new());
}

#[test]
fn number_text_covers_every_plain_kind() {
    let d = [0xFE, 0xFF, 0x00, 0x3C, 0, 0, 0, 0, 0, 0, 0, 0];
    let text = |kind, name| number_text(kind, name, &d, 0);
    assert_eq!(text(ty::BOOLEAN, "x"), Ok(Some("true".to_owned())));
    assert_eq!(text(ty::SBYTE, "x"), Ok(Some("-2".to_owned())));
    assert_eq!(text(ty::UBYTE, "x"), Ok(Some("254".to_owned())));
    assert_eq!(text(ty::BYTE_ENUM, "x"), Ok(Some("254".to_owned())));
    assert_eq!(text(ty::SSHORT, "x"), Ok(Some("-2".to_owned())));
    assert_eq!(text(ty::USHORT, "x"), Ok(Some("65534".to_owned())));
    assert_eq!(text(ty::SHORT_ENUM, "x"), Ok(Some("65534".to_owned())));
    assert_eq!(text(ty::SINT, "x"), Ok(Some("1006698494".to_owned())));
    assert_eq!(text(ty::UINT, "color"), Ok(Some("0x3C00FFFE".to_owned())));
    assert_eq!(text(ty::ULONG2, "x"), Ok(Some("1006698494".to_owned())));
    assert_eq!(text(ty::STRUCTURE, "x"), Ok(None));
    assert_eq!(number_text(ty::UINT, "x", &d, 10), Err("read of 4 bytes at 0xa beyond block of 0xc".to_owned()));
    assert_eq!(number_text(ty::ULONG, "x", &d, 8), Err("read of 8 bytes at 0x8 beyond block of 0xc".to_owned()));
}

#[test]
fn vector_len_names_the_float_count() {
    assert_eq!(vector_len(ty::VEC2), Some(2));
    assert_eq!(vector_len(ty::VEC3), Some(3));
    assert_eq!(vector_len(ty::FLOAT_XYZ), Some(3));
    assert_eq!(vector_len(ty::VEC3_PADDED), Some(3));
    assert_eq!(vector_len(ty::FLOAT_XYZW), Some(4));
    assert_eq!(vector_len(ty::FLOAT), None);
}

#[test]
fn byte_array_text_reads_each_item_type() {
    let d = [1u8, 0xFF, 2, 0, 0xFE, 0xFF, 0, 0];
    assert_eq!(byte_array_text(&d, 0, 2, ty::SBYTE), Ok(vec!["1".to_owned(), "-1".to_owned()]));
    assert_eq!(byte_array_text(&d, 0, 2, ty::UBYTE), Ok(vec!["1".to_owned(), "255".to_owned()]));
    assert_eq!(byte_array_text(&d, 2, 2, ty::SSHORT), Ok(vec!["2".to_owned(), "-2".to_owned()]));
    assert_eq!(byte_array_text(&d, 2, 2, ty::USHORT), Ok(vec!["2".to_owned(), "65534".to_owned()]));
    assert_eq!(byte_array_text(&d, 4, 1, ty::SINT), Ok(vec!["65534".to_owned()]));
    assert_eq!(byte_array_text(&d, 4, 1, ty::UINT), Ok(vec!["65534".to_owned()]));
    assert_eq!(byte_array_text(&1.5f32.to_le_bytes(), 0, 1, ty::FLOAT), Ok(vec!["1.5".to_owned()]));
    assert_eq!(byte_array_text(&d, 0, 3, 0x77), Ok(vec!["01FF02".to_owned()]));
    assert_eq!(byte_array_text(&d, 6, 3, ty::UBYTE), Err("offset 0x8 beyond block".to_owned()));
    assert_eq!(byte_array_text(&d, 6, 2, ty::UINT), Err("read of 4 bytes at 0x6 beyond block of 0x8".to_owned()));
    assert_eq!(byte_array_text(&d, 7, 2, 0x77), Err("offset 0x8 beyond block".to_owned()));
}

#[test]
fn map_header_reads_maps_and_tables_differently() {
    let mut d = vec![0u8; 24];
    put(&mut d, 0, &5u32.to_le_bytes());
    put(&mut d, 4, &9u32.to_le_bytes());
    put(&mut d, 8, &0x1234u64.to_le_bytes());
    put(&mut d, 16, &3u16.to_le_bytes());
    let map = map_header(&d, 0, false).unwrap();
    assert_eq!((map.ptr, map.groups, map.count), (0x1234, 0, 3));
    let table = map_header(&d, 0, true).unwrap();
    assert_eq!((table.ptr, table.groups, table.count), (0x1234, 5, 9));
    assert_eq!(
        map_header(&d[..17], 0, false).map(|_| ()),
        Err("read of 2 bytes at 0x10 beyond block of 0x11".to_owned())
    );
    assert!(map_header(&d, 8, false).is_err());
}

#[test]
fn map_entry_indices_swap_for_tables() {
    assert_eq!(map_entry_indices(3 << 16 | 4, false), (3, 4));
    assert_eq!(map_entry_indices(3 << 16 | 4, true), (4, 3));
}

#[test]
fn array_items_know_their_sizes_and_texts() {
    let sizes = [
        (ty::UINT, 4, Some(10)),
        (ty::USHORT, 2, Some(10)),
        (ty::UBYTE, 1, Some(10)),
        (ty::ULONG, 8, Some(10)),
        (ty::ULONG2, 8, Some(10)),
        (ty::SINT, 4, Some(10)),
        (ty::SSHORT, 2, Some(10)),
        (ty::FLOAT, 4, Some(10)),
        (ty::FLOAT_XYZ, 16, None),
        (ty::FLOAT_XYZW, 16, None),
        (ty::HASH64, 8, None),
        (ty::HASH, 4, None),
        (ty::HASH2, 4, None),
    ];
    for (kind, size, columns) in sizes {
        let items = array_items(kind).unwrap_or_else(|| panic!("no items for {kind:#x}"));
        assert_eq!((items.size, items.columns), (size, columns), "type {kind:#x}");
    }
    assert!(array_items(ty::BOOLEAN).is_none());
    assert!(array_items(ty::STRUCTURE).is_none());
    assert_eq!((array_items(ty::SINT).unwrap().text)(&(-3i32).to_le_bytes()), "-3");
    assert_eq!((array_items(ty::UBYTE).unwrap().text)(&[200]), "200");
    assert_eq!((array_items(ty::HASH64).unwrap().text)(&[0; 8]), "");
    assert_eq!((array_items(ty::HASH).unwrap().text)(&[0; 4]), "");
}

#[test]
fn small_text_helpers_format_hashes_vectors_and_pointers() {
    assert_eq!(hash64_text(0), "");
    assert_eq!(hash64_text(0xAB), "hash_00000000000000AB");
    assert_eq!(vector_attrs("v", &[1.0, 2.5]), "v x=\"1\" y=\"2.5\"");
    assert_eq!(vector_attrs("v", &[1.0, 2.0, 3.0, 4.0, 5.0]), "v x=\"1\" y=\"2\" z=\"3\" w=\"4\"");
    assert_eq!(
        float4_text(&[1.0f32, 2.0, 3.0, 0.5].iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<_>>()),
        "1, 2, 3, 0.5"
    );
    assert_eq!(unpack_with(0x0030_5002, 12), (2, 0x305));
    assert_eq!(unpack_with(3 | 0x40 << 20, 20), (3, 0x40));
    assert_eq!(unpack_with(3 | 0x40 << 20, 12), (3, 0x40 << 8));
    assert!(is_meta(VERSION) && is_meta(VERSION_RDR2) && !is_meta(5));
    assert!(is_gta6(b"0123456789abcdef0DRP\x7a\0\0\0"));
    assert!(!is_gta6(b"short"));
}

#[test]
fn chars_are_cut_at_the_zero_or_the_data_end() {
    let site = |data| Site { level: 0, block_id: 1, data, at: 1, depth: 0 };
    let mut w = Writer::default();
    chars_entry(&mut w, &site(b"xab\0cd"), 5, "n");
    chars_entry(&mut w, &site(b"xabc"), 9, "n");
    chars_entry(&mut w, &site(b"x"), 4, "n");
    assert_eq!(w.out, "<n>ab</n>\n<n>abc</n>\n<n></n>\n");
}

#[test]
fn the_array_helper_rejects_missing_blocks_and_short_data() {
    let m = meta(vec![], vec![("Arr", vec![1, 2, 3, 4, 5, 6])]);
    assert_eq!(m.array(ptr(1, 0), 1, 4), Ok(vec![1, 2, 3, 4]));
    assert_eq!(m.array(ptr(2, 0), 1, 4), Err("array block 2 missing".to_owned()));
    assert_eq!(m.array(ptr(1, 4), 1, 4), Err("array block 2 missing".to_owned()));
    assert_eq!(m.array(ptr(0, 0), 1, 4), Err("array block 0 missing".to_owned()));
    assert_eq!(m.array(ptr(1, 0), 0, 4), Ok(vec![]));
}

#[test]
fn the_enum_string_of_a_flag_ignores_bits_outside_the_value() {
    let mut m = meta(vec![], vec![]);
    m.enums.insert(7, vec![(nm("FlA"), 0), (nm("FlB"), -1), (nm("FlC"), 31)]);
    let e = Entry { key: 7, kind: ty::INT_FLAGS1, ..Entry::default() };
    assert_eq!(m.enum_string(&e, -1), "FlA, FlC");
    let plain = Entry { key: 7, kind: ty::INT_ENUM, ..Entry::default() };
    assert_eq!(m.enum_string(&plain, 31), "FlC");
    assert_eq!(m.enum_string(&plain, 5), "5");
}
