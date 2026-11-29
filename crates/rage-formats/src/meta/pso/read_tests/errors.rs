use super::support::{array_spec, be, header, lines, one, parse_spec, read, root_only};
use super::*;

/// The XML and the errors of a file with one field of this kind whose data is `data`.
fn field_xml(kind: u8, sub: u8, key: u32, data: &[u8]) -> (String, Vec<String>) {
    read(&one(false, |d, buf| {
        let at = d.add("tf", kind, sub, data.len().max(4), key);
        put(buf, at, data);
    }))
}

fn array_field(item: (u8, u8, u32), sub: u8, header: &[u8]) -> Spec {
    one(false, |d, buf| {
        let i = d.info(item.0, item.1, item.2);
        let at = d.add("tf", ARRAY, sub, 16, i);
        put(buf, at, header);
    })
}

#[test]
fn unexpected_types_and_subtypes_are_errors_in_the_field() {
    let zero = [0u8; 16];
    let cases: [(u8, u8, &str); 8] = [
        (0x3F, 0, "unexpected data type 0x3f"),
        (UINT, 2, "unexpected integer subtype 2"),
        (FLAGS, 3, "unexpected flags subtype 3"),
        (ENUM, 5, "unexpected enum subtype 5"),
        (STRING, 5, "unexpected string subtype 5"),
        (STRUCTURE, 1, "unexpected structure subtype 1"),
        (MAP, 0, "unexpected map subtype 0"),
        (ARRAY, 1, "ARRAYINFO not found for tf"),
    ];
    for (kind, sub, message) in cases {
        let key = if kind == ARRAY { 0x7F } else { 0 };
        let (xml, errors) = field_xml(kind, sub, key, &zero);
        assert_eq!(errors, [format!("tf: {message}")], "kind {kind:#x}");
        assert_eq!(xml, lines(&["<tsone>", &format!(" <error>tf: {message}</error>"), "</tsone>"]), "kind {kind:#x}");
    }
}

#[test]
fn a_field_beyond_the_data_is_an_error() {
    let spec = one(false, |d, _| {
        d.entries.push(Field { name: nm("tf"), kind: UINT, sub: 0, offset: 60000, key: 0 });
    });
    let errors = root_only(&spec);
    assert_eq!(errors.len(), 1);
    assert!(errors[0].starts_with("tf: read of 4 bytes at 0xea70 beyond data of 0x"), "{errors:?}");
    let spec = one(false, |d, _| {
        d.entries.push(Field { name: nm("tb"), kind: BOOL, sub: 0, offset: 60000, key: 0 });
        d.entries.push(Field { name: nm("to"), kind: OPAQUE16, sub: 0, offset: 60000, key: 0 });
    });
    let errors = root_only(&spec);
    assert!(errors[0].starts_with("tb: offset 0xea70 beyond data"), "{errors:?}");
    assert_eq!(errors[1], "to: 16 bytes beyond the data");
}

#[test]
fn a_missing_root_block_or_structure_is_an_error() {
    let mut spec = one(false, |d, _| {
        d.add("tf", UINT, 0, 4, 0);
    });
    spec.root = 3;
    let pso = parse_spec(&spec);
    assert_eq!(pso.to_xml().1, ["block 3 not found"]);
    assert_eq!(pso.root_type(), None);
    let mut spec = one(false, |_, _| {});
    spec.blocks[0].0 = nm("tsnone");
    let pso = parse_spec(&spec);
    assert_eq!(pso.to_xml().1, ["structure info tsnone not found"]);
    assert_eq!(pso.root_type().as_deref(), Some("tsnone"));
}

#[test]
fn a_structure_that_contains_itself_stops_at_the_depth_limit() {
    let spec = one(false, |d, _| {
        d.add("tself", STRUCTURE, 0, 4, nm("tsone"));
    });
    let (xml, errors) = read(&spec);
    assert_eq!(errors, ["structures nested too deeply"]);
    assert_eq!(xml.matches("<tself>").count(), 65);
}

#[test]
fn the_output_stops_at_the_limit() {
    let spec = array_spec(false);
    let (xml, errors) = parse_spec(&spec).to_xml_with_limit(40);
    assert_eq!(errors, ["output truncated at 0 MB: the data nests too much to show in full"]);
    assert!(xml.ends_with("</error>\n"));
}

#[test]
fn array_problems_are_errors_in_the_field() {
    let missing_block = array_field((STRUCTURE, 0, nm("tsone")), 0, &header(9, 0, 2));
    assert_eq!(root_only(&missing_block), ["tf: array block 9 not found"]);
    let unknown_item = array_field((STRUCTURE, 0, 0x1234), 0, &header(1, 0, 2));
    assert_eq!(root_only(&unknown_item), ["tf: array item structure not found"]);
    let beyond = array_field((UINT, 0, 0), 0, &header(1, 0, 1000));
    assert_eq!(root_only(&beyond), ["tf: array of 1000 at 0x10 beyond data"]);
    let unsupported = array_field((0x3F, 0, 0), 0, &header(1, 0, 1));
    assert_eq!(root_only(&unsupported), ["tf: unsupported array item type 0x3f"]);
    let strings = array_field((STRING, 4, 0), 0, &header(1, 0, 1));
    assert_eq!(root_only(&strings), ["tf: unexpected string array subtype 4"]);
    let subtype = array_field((UINT, 0, 0), 3, &header(1, 0, 1));
    assert_eq!(root_only(&subtype), ["tf: unsupported array subtype 3"]);
    let pointers = array_field((STRUCTURE, 3, nm("tsone")), 0, &header(1, 0, 1000));
    assert_eq!(root_only(&pointers), ["tf: array of 1000 at 0x10 beyond data"]);
    let enums = array_field((ENUM, 0, 0), 0, &header(1, 0, 1000));
    assert_eq!(root_only(&enums), ["tf: array of 1000 at 0x10 beyond data"]);
}

#[test]
fn empty_arrays_are_empty_elements() {
    let mut item = Def::new("tsitem");
    item.add("ival", UINT, 0, 4, 0);
    for kind in [(STRUCTURE, 0, nm("tsitem")), (STRUCTURE, 3, nm("tsitem")), (UINT, 0, 0)] {
        let mut spec = array_field(kind, 0, &header(1, 0, 0));
        spec.structs.push(item.clone());
        let (xml, errors) = read(&spec);
        assert!(errors.is_empty(), "{errors:?}");
        let tag = if kind == (STRUCTURE, 0, nm("tsitem")) { "tf itemType=\"tsitem\"" } else { "tf" };
        assert_eq!(xml, lines(&["<tsone>", &format!(" <{tag} />"), "</tsone>"]));
    }
}

#[test]
fn a_structure_array_longer_than_its_block_stops_at_the_block_end() {
    let mut item = Def::new("tsitem");
    item.add("ival", UINT, 0, 4, 0);
    let mut spec = array_field((STRUCTURE, 0, nm("tsitem")), 0, &header(1, 0, 3));
    spec.blocks.insert(0, (item.name, [be(1), be(2)].concat()));
    spec.root = 2;
    spec.structs.push(item);
    let (xml, errors) = read(&spec);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(xml.matches("<Item>").count(), 2);
}

#[test]
fn a_nested_array_whose_inner_array_fails_closes_its_element() {
    let spec = one(false, |d, _| {
        let number = d.info(UINT, 0, 0);
        let inner = d.info(ARRAY, 3, number);
        d.add("tf", ARRAY, 1, 32, 2 << 16 | inner);
    });
    let (xml, errors) = read(&spec);
    assert_eq!(errors, ["tf: unsupported array subtype 3"]);
    assert_eq!(
        xml,
        lines(&["<tsone>", " <tf>", " </tf>", " <error>tf: unsupported array subtype 3</error>", "</tsone>"])
    );
}
