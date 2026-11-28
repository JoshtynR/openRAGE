use super::support::{entry, info, lines, meta, nm, ptr, put, single};
use super::*;

fn item_struct(entries: Vec<Entry>) -> Vec<(&'static str, StructInfo)> {
    vec![("TI", StructInfo { size: 4, entries: vec![entry("tv", 0, ty::UINT, 0)] }), ("TS", info(entries))]
}

#[test]
fn nested_structures_are_written_inline_or_through_pointers() {
    let mut d = Vec::new();
    put(&mut d, 0, &5u32.to_le_bytes());
    put(&mut d, 8, &ptr(2, 0).to_le_bytes());
    put(&mut d, 16, &[0; 8]);
    let m = meta(
        item_struct(vec![
            entry("tin", 0, ty::STRUCTURE, nm("TI")),
            entry("tptr", 8, ty::STRUCTURE_POINTER, 0),
            entry("tnull", 16, ty::STRUCTURE_POINTER, 0),
        ]),
        vec![("TS", d), ("TI", 9u32.to_le_bytes().to_vec())],
    );
    assert_eq!(
        m.to_xml().0,
        lines(&[
            "<TS>",
            " <tin>",
            "  <tv value=\"5\" />",
            " </tin>",
            " <tptr type=\"TI\">",
            "  <tv value=\"9\" />",
            " </tptr>",
            " <tnull />",
            "</TS>",
        ])
    );
}

#[test]
fn a_structure_that_contains_itself_stops_at_the_depth_limit() {
    let m = meta(vec![("TS", info(vec![entry("tself", 0, ty::STRUCTURE, nm("TS"))]))], vec![("TS", vec![0; 8])]);
    let (xml, errors) = m.to_xml();
    assert_eq!(errors, ["structures nested too deeply"]);
    assert_eq!(xml.matches("<tself>").count(), 65);
}

#[test]
fn a_missing_block_or_structure_info_is_an_error() {
    let mut m = single(vec![], vec![]);
    m.root_block = 3;
    assert_eq!(m.to_xml().1, ["block 3 not found"]);
    assert_eq!(m.root_type(), None);
    let m = meta(vec![], vec![("Unknown", vec![0])]);
    assert_eq!(m.to_xml().1, ["structure info Unknown not found"]);
    assert_eq!(m.root_type().as_deref(), Some("Unknown"));
}

#[test]
fn number_arrays_wrap_after_ten_items() {
    let mut d = Vec::new();
    put(&mut d, 0, &ptr(2, 0).to_le_bytes());
    put(&mut d, 8, &12u16.to_le_bytes());
    let items: Vec<u8> = (0..12u32).flat_map(|i| i.to_le_bytes()).collect();
    let m = meta(
        vec![("TS", info(vec![entry("", 0, ty::UINT, 0), entry("tarr", 0, ty::ARRAY, 0)]))],
        vec![("TS", d), ("Arr", items)],
    );
    assert_eq!(m.to_xml().0, lines(&["<TS>", " <tarr>", "  0 1 2 3 4 5 6 7 8 9", "  10 11", " </tarr>", "</TS>"]));
}

#[test]
fn every_integer_array_type_reads_its_items() {
    let cases: [(u8, Vec<u8>, &str); 7] = [
        (ty::UBYTE, vec![1, 255], "1 255"),
        (ty::USHORT, vec![1, 0, 255, 255], "1 65535"),
        (ty::SSHORT, vec![255, 255, 2, 0], "-1 2"),
        (ty::SINT, (-7i32).to_le_bytes().into_iter().chain(8i32.to_le_bytes()).collect(), "-7 8"),
        (ty::UINT, 4_000_000_000u32.to_le_bytes().into_iter().chain(1u32.to_le_bytes()).collect(), "4000000000 1"),
        (ty::ULONG, (1u64 << 33).to_le_bytes().into_iter().chain(2u64.to_le_bytes()).collect(), "8589934592 2"),
        (ty::FLOAT, 0.5f32.to_le_bytes().into_iter().chain(2.0f32.to_le_bytes()).collect(), "0.5 2"),
    ];
    for (kind, items, text) in cases {
        let mut d = Vec::new();
        put(&mut d, 0, &ptr(2, 0).to_le_bytes());
        put(&mut d, 8, &2u16.to_le_bytes());
        let m = meta(
            vec![("TS", info(vec![entry("", 0, kind, 0), entry("tarr", 0, ty::ARRAY, 0)]))],
            vec![("TS", d), ("Arr", items)],
        );
        assert_eq!(m.to_xml().0, lines(&["<TS>", &format!(" <tarr>{text}</tarr>"), "</TS>"]), "type {kind:#x}");
    }
}

#[test]
fn vector_and_hash_arrays_have_one_item_element_per_entry() {
    let mut d = Vec::new();
    put(&mut d, 0, &ptr(2, 0).to_le_bytes());
    put(&mut d, 8, &1u16.to_le_bytes());
    put(&mut d, 16, &ptr(3, 0).to_le_bytes());
    put(&mut d, 24, &2u16.to_le_bytes());
    put(&mut d, 32, &ptr(4, 0).to_le_bytes());
    put(&mut d, 40, &1u16.to_le_bytes());
    let floats: Vec<u8> = [1.0f32, 2.0, 3.0, 0.0].iter().flat_map(|f| f.to_le_bytes()).collect();
    let hashes: Vec<u8> = joaat("arrname").to_le_bytes().into_iter().chain(0u32.to_le_bytes()).collect();
    let m = meta(
        vec![(
            "TS",
            info(vec![
                entry("", 0, ty::FLOAT_XYZ, 0),
                entry("tvec", 0, ty::ARRAY, 0),
                entry("", 0, ty::HASH, 0),
                entry("thash", 16, ty::ARRAY, 0),
                entry("", 0, ty::HASH64, 0),
                entry("th64", 32, ty::ARRAY, 0),
            ]),
        )],
        vec![("TS", d), ("Vec", floats), ("Hash", hashes), ("H64", 0xFFu64.to_le_bytes().to_vec())],
    );
    nm("arrname");
    assert_eq!(
        m.to_xml().0,
        lines(&[
            "<TS>",
            " <tvec>",
            "  <Item>1, 2, 3, 0</Item>",
            " </tvec>",
            " <thash>",
            "  <Item>arrname</Item>",
            "  <Item></Item>",
            " </thash>",
            " <th64>",
            "  <Item>hash_00000000000000FF</Item>",
            " </th64>",
            "</TS>",
        ])
    );
}

#[test]
fn a_number_array_continues_in_the_next_block() {
    let mut d = Vec::new();
    put(&mut d, 0, &ptr(2, 0).to_le_bytes());
    put(&mut d, 8, &3u16.to_le_bytes());
    let first: Vec<u8> = [1u32, 2].iter().flat_map(|v| v.to_le_bytes()).collect();
    let m = meta(
        vec![("TS", info(vec![entry("", 0, ty::UINT, 0), entry("tarr", 0, ty::ARRAY, 0)]))],
        vec![("TS", d), ("Arr", first), ("Arr", 3u32.to_le_bytes().to_vec())],
    );
    assert_eq!(m.to_xml().0, lines(&["<TS>", " <tarr>1 2 3</tarr>", "</TS>"]));
    let mut broken = m.clone();
    broken.blocks.pop();
    assert_eq!(broken.to_xml().1, ["tarr: array block 3 missing"]);
}

#[test]
fn an_array_of_an_unsupported_item_type_is_an_error() {
    let m = single(vec![entry("", 0, ty::BOOLEAN, 0), entry("tarr", 0, ty::ARRAY, 0)], vec![0; 16]);
    assert_eq!(m.to_xml().1, ["tarr: unexpected array item type 0x01"]);
}

#[test]
fn structure_arrays_list_their_items() {
    let mut d = Vec::new();
    put(&mut d, 0, &ptr(2, 0).to_le_bytes());
    put(&mut d, 8, &2u16.to_le_bytes());
    put(&mut d, 16, &ptr(2, 0).to_le_bytes());
    put(&mut d, 24, &[0; 8]);
    let items: Vec<u8> = [1u32, 2].iter().flat_map(|v| v.to_le_bytes()).collect();
    let m = meta(
        item_struct(vec![
            entry("", 0, ty::STRUCTURE, nm("TI")),
            entry("tarr", 0, ty::ARRAY, 0),
            entry("", 0, ty::STRUCTURE, nm("TI")),
            entry("tempty", 16, ty::ARRAY, 0),
        ]),
        vec![("TS", d), ("TI", items)],
    );
    assert_eq!(
        m.to_xml().0,
        lines(&[
            "<TS>",
            " <tarr itemType=\"TI\">",
            "  <Item>",
            "   <tv value=\"1\" />",
            "  </Item>",
            "  <Item>",
            "   <tv value=\"2\" />",
            "  </Item>",
            " </tarr>",
            " <tempty itemType=\"TI\" />",
            "</TS>",
        ])
    );
}

#[test]
fn a_structure_array_of_an_unknown_structure_is_an_error() {
    let mut d = Vec::new();
    put(&mut d, 8, &1u16.to_le_bytes());
    let m = single(vec![entry("", 0, ty::STRUCTURE, 0x1234), entry("tarr", 0, ty::ARRAY, 0)], d);
    assert_eq!(m.to_xml().1, ["tarr: array item structure not found"]);
}

#[test]
fn structure_pointer_arrays_list_typed_items() {
    let mut d = Vec::new();
    put(&mut d, 0, &ptr(2, 0).to_le_bytes());
    put(&mut d, 8, &2u16.to_le_bytes());
    put(&mut d, 16, &0u64.to_le_bytes());
    put(&mut d, 24, &0u16.to_le_bytes());
    let mut pointers = ptr(3, 0).to_le_bytes().to_vec();
    pointers.extend_from_slice(&0u64.to_le_bytes());
    let m = meta(
        item_struct(vec![
            entry("", 0, ty::STRUCTURE_POINTER, 0),
            entry("tarr", 0, ty::ARRAY, 0),
            entry("", 0, ty::STRUCTURE_POINTER, 0),
            entry("tempty", 16, ty::ARRAY, 0),
        ]),
        vec![("TS", d), ("Ptrs", pointers), ("TI", 9u32.to_le_bytes().to_vec())],
    );
    assert_eq!(
        m.to_xml().0,
        lines(&[
            "<TS>",
            " <tarr>",
            "  <Item type=\"TI\">",
            "   <tv value=\"9\" />",
            "  </Item>",
            "  <Item />",
            " </tarr>",
            " <tempty />",
            "</TS>",
        ])
    );
}
