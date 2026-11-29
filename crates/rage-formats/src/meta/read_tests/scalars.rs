use super::support::{entry, info, lines, meta, nm, ptr, put, single};
use super::*;

#[test]
fn plain_numbers_are_written_as_value_elements() {
    let mut d = Vec::new();
    put(&mut d, 0, &[1, 200, 0xFE, 7]);
    put(&mut d, 4, &65535u16.to_le_bytes());
    put(&mut d, 6, &(-3i16).to_le_bytes());
    put(&mut d, 8, &0x3C00u16.to_le_bytes());
    put(&mut d, 12, &(-5i32).to_le_bytes());
    put(&mut d, 16, &4_000_000_000u32.to_le_bytes());
    put(&mut d, 20, &1.5f32.to_le_bytes());
    put(&mut d, 24, &(1u64 << 40).to_le_bytes());
    put(&mut d, 32, &0xFF00FF00u32.to_le_bytes());
    let m = single(
        vec![
            entry("tbool", 0, ty::BOOLEAN, 0),
            entry("tubyte", 1, ty::UBYTE, 0),
            entry("tsbyte", 2, ty::SBYTE, 0),
            entry("tbenum", 3, ty::BYTE_ENUM, 0),
            entry("tushort", 4, ty::USHORT, 0),
            entry("tsshort", 6, ty::SSHORT, 0),
            entry("thalf", 8, ty::HALF, 0),
            entry("tsint", 12, ty::SINT, 0),
            entry("tuint", 16, ty::UINT, 0),
            entry("tfloat", 20, ty::FLOAT, 0),
            entry("tulong", 24, ty::ULONG, 0),
            entry("color", 32, ty::UINT, 0),
        ],
        d,
    );
    let (xml, errors) = m.to_xml();
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        xml,
        lines(&[
            "<TS>",
            " <tbool value=\"true\" />",
            " <tubyte value=\"200\" />",
            " <tsbyte value=\"-2\" />",
            " <tbenum value=\"7\" />",
            " <tushort value=\"65535\" />",
            " <tsshort value=\"-3\" />",
            " <thalf value=\"1\" />",
            " <tsint value=\"-5\" />",
            " <tuint value=\"4000000000\" />",
            " <tfloat value=\"1.5\" />",
            " <tulong value=\"1099511627776\" />",
            " <color value=\"0xFF00FF00\" />",
            "</TS>",
        ])
    );
}

#[test]
fn the_file_name_goes_on_the_root_tag() {
    let mut m = single(vec![entry("tbool", 0, ty::BOOLEAN, 0)], vec![0]);
    m.name = "a<b".to_owned();
    assert_eq!(m.to_xml().0, lines(&["<TS name=\"a&lt;b\">", " <tbool value=\"false\" />", "</TS>"]));
    assert_eq!(m.root_type().as_deref(), Some("TS"));
}

#[test]
fn vectors_are_written_as_attributes() {
    let mut d = Vec::new();
    for (i, v) in [1.0f32, 2.0, 1.0, 2.0, 3.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0].iter().enumerate() {
        put(&mut d, i * 4, &v.to_le_bytes());
    }
    let m = single(
        vec![
            entry("tv2", 0, ty::VEC2, 0),
            entry("tv3", 8, ty::FLOAT_XYZ, 0),
            entry("tv3p", 8, ty::VEC3_PADDED, 0),
            entry("tv4", 32, ty::FLOAT_XYZW, 0),
        ],
        d,
    );
    assert_eq!(
        m.to_xml().0,
        lines(&[
            "<TS>",
            " <tv2 x=\"1\" y=\"2\" />",
            " <tv3 x=\"1\" y=\"2\" z=\"3\" />",
            " <tv3p x=\"1\" y=\"2\" z=\"3\" />",
            " <tv4 x=\"1\" y=\"2\" z=\"3\" w=\"4\" />",
            "</TS>",
        ])
    );
}

#[test]
fn enums_and_flags_are_written_as_names() {
    let mut d = Vec::new();
    put(&mut d, 0, &2i32.to_le_bytes());
    put(&mut d, 4, &99i32.to_le_bytes());
    put(&mut d, 8, &5i32.to_le_bytes());
    put(&mut d, 12, &5i32.to_le_bytes());
    put(&mut d, 16, &0x8006u16.to_le_bytes());
    put(&mut d, 20, &0i32.to_le_bytes());
    // 0x64 (short flags) are bits like the other flags, and only sixteen of them.
    let mut m = single(
        vec![
            entry("te1", 0, ty::INT_ENUM, nm("EnumA")),
            entry("te2", 4, ty::INT_ENUM, nm("EnumA")),
            entry("tfl", 8, ty::INT_FLAGS2, nm("EnumF")),
            entry("tnokey", 12, ty::INT_FLAGS2, nm("EnumNone")),
            entry("tsfl", 16, ty::SHORT_FLAGS, nm("EnumF")),
            entry("tzero", 20, ty::INT_FLAGS2, nm("EnumF")),
        ],
        d,
    );
    m.enums.insert(nm("EnumA"), vec![(nm("ValA"), 1), (nm("ValB"), 2)]);
    m.enums.insert(
        nm("EnumF"),
        vec![(nm("FlA"), 0), (nm("FlB"), 1), (nm("FlC"), 2), (nm("Fl15"), 15), (nm("Fl20"), 20), (nm("FlHigh"), 40)],
    );
    assert_eq!(
        m.to_xml().0,
        lines(&[
            "<TS>",
            " <te1>ValB</te1>",
            " <te2>99</te2>",
            " <tfl>FlA, FlC</tfl>",
            " <tnokey>5</tnokey>",
            " <tsfl>FlB, FlC, Fl15</tsfl>",
            " <tzero />",
            "</TS>",
        ])
    );
}

#[test]
fn rdr2_int_flags_are_one_byte() {
    let mut m = single(vec![entry("tfl", 0, ty::INT_FLAGS1, nm("EnumF"))], vec![0b11, 0xFF, 0xFF, 0xFF]);
    m.offset_shift = 20;
    m.enums.insert(nm("EnumF"), vec![(nm("FlA"), 0), (nm("FlB"), 1), (nm("FlC"), 2)]);
    assert_eq!(m.to_xml().0, lines(&["<TS>", " <tfl>FlA, FlB</tfl>", "</TS>"]));
}

#[test]
fn hashes_are_written_as_names_or_hex() {
    let mut d = Vec::new();
    put(&mut d, 0, &joaat("someasset").to_le_bytes());
    put(&mut d, 8, &0xABu64.to_le_bytes());
    put(&mut d, 16, &[0; 8]);
    let m = single(
        vec![
            entry("th", 0, ty::HASH, 0),
            entry("th0", 4, ty::HASH2, 0),
            entry("th64", 8, ty::HASH64, 0),
            entry("th640", 16, ty::HASH64, 0),
        ],
        d,
    );
    nm("someasset");
    assert_eq!(
        m.to_xml().0,
        lines(&[
            "<TS>",
            " <th>someasset</th>",
            " <th0 />",
            " <th64>hash_00000000000000AB</th64>",
            " <th640></th640>",
            "</TS>",
        ])
    );
}

#[test]
fn matrices_and_opaque_values_are_written_as_rows_and_bytes() {
    let mut d = Vec::new();
    for i in 0..16 {
        put(&mut d, i * 4, &(i as f32).to_le_bytes());
    }
    put(&mut d, 64, &[0xAB, 0x01]);
    put(&mut d, 80, &[0]);
    let m = single(
        vec![entry("tm4", 0, ty::MATRIX, 0), entry("tm34", 0, ty::MATRIX34, 0), entry("topq", 64, ty::OPAQUE16, 0)],
        d,
    );
    assert_eq!(
        m.to_xml().0,
        lines(&[
            "<TS>",
            " <tm4>",
            "  0 1 2 3",
            "  4 5 6 7",
            "  8 9 10 11",
            "  12 13 14 15",
            " </tm4>",
            " <tm34>",
            "  0 1 2 3",
            "  4 5 6 7",
            "  8 9 10 11",
            " </tm34>",
            " <topq>AB 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00</topq>",
            "</TS>",
        ])
    );
}

#[test]
fn a_value_of_an_unknown_type_is_an_error_element() {
    let m = single(vec![entry("tx", 0, 0x7E, 0), entry("tb", 0, ty::BOOLEAN, 0)], vec![1]);
    let (xml, errors) = m.to_xml();
    assert_eq!(
        xml,
        lines(&["<TS>", " <error>tx: unexpected data type 0x7e</error>", " <tb value=\"true\" />", "</TS>"])
    );
    assert_eq!(errors, ["tx: unexpected data type 0x7e"]);
}

#[test]
fn reading_beyond_the_block_is_an_error_element() {
    let m = single(vec![entry("tu", 0, ty::UINT, 0), entry("tb", 8, ty::BOOLEAN, 0)], vec![1, 2]);
    let (_, errors) = m.to_xml();
    assert_eq!(errors, ["tu: read of 4 bytes at 0x0 beyond block of 0x2", "tb: offset 0x8 beyond block"]);
}

#[test]
fn strings_are_read_through_pointers() {
    let mut d = Vec::new();
    put(&mut d, 0, &ptr(2, 0).to_le_bytes());
    put(&mut d, 8, &5u16.to_le_bytes());
    put(&mut d, 16, &ptr(2, 6).to_le_bytes());
    put(&mut d, 24, b"abc\0xxxx");
    put(&mut d, 32, &0u64.to_le_bytes());
    put(&mut d, 40, &ptr(9, 0).to_le_bytes());
    put(&mut d, 48, &3u16.to_le_bytes());
    let m = meta(
        vec![(
            "TS",
            info(vec![
                entry("tcp", 0, ty::CHAR_POINTER, 0),
                entry("tsp", 16, ty::STRING_POINTER, 0),
                entry("tac", 24, ty::ARRAY_OF_CHARS, 8),
                entry("tnull", 32, ty::CHAR_POINTER, 0),
                entry("tnullsp", 32, ty::STRING_POINTER, 0),
                entry("tbad", 40, ty::CHAR_POINTER, 0),
            ]),
        )],
        vec![("TS", d), ("Str", b"hello <w>\0\0".to_vec())],
    );
    let (xml, errors) = m.to_xml();
    assert_eq!(
        xml,
        lines(&[
            "<TS>",
            " <tcp>hello</tcp>",
            " <tsp>&lt;w&gt;</tsp>",
            " <tac>abc</tac>",
            " <tnull></tnull>",
            " <tnullsp></tnullsp>",
            " <error>tbad: string block 9 missing</error>",
            "</TS>",
        ])
    );
    assert_eq!(errors, ["tbad: string block 9 missing"]);
}

#[test]
fn byte_arrays_follow_the_item_type_of_the_array_info() {
    let d = vec![1, 0xFF, 3, 4];
    let m = meta(
        vec![(
            "TS",
            info(vec![
                entry("", 0, ty::SBYTE, 0),
                entry("tsb", 0, ty::ARRAY_OF_BYTES, 4),
                entry("", 0, ty::USHORT, 0),
                entry("tus", 0, ty::ARRAY_OF_BYTES, 2),
                entry("", 0, 0x77, 0),
                entry("traw", 0, ty::ARRAY_OF_BYTES, 3),
            ]),
        )],
        vec![("TS", d)],
    );
    assert_eq!(
        m.to_xml().0,
        lines(&["<TS>", " <tsb>1 -1 3 4</tsb>", " <tus>65281 1027</tus>", " <traw>01FF03</traw>", "</TS>"])
    );
}

#[test]
fn a_data_block_pointer_shows_the_whole_block() {
    let mut d = Vec::new();
    put(&mut d, 0, &ptr(2, 0).to_le_bytes());
    put(&mut d, 8, &ptr(7, 0).to_le_bytes());
    let m = meta(
        vec![(
            "TS",
            info(vec![entry("tblob", 0, ty::DATA_BLOCK_POINTER, 0), entry("tnone", 8, ty::DATA_BLOCK_POINTER, 0)]),
        )],
        vec![("TS", d), ("Blob", vec![1, 0xAB])],
    );
    assert_eq!(m.to_xml().0, lines(&["<TS>", " <tblob>01 AB</tblob>", " <tnone />", "</TS>"]));
}
