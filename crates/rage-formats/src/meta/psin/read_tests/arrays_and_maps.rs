use super::support::{M, ROOT, Sd, file, pointer, put, single, wrap, xml_of};
use super::*;

fn array_members() -> Vec<M> {
    vec![
        (ELEMENT, 0, 0x13, 0, 0),
        (0x8001, 0, 0x50, 0, 3),
        (0x8002, 8, 0x54, 0, 0),
        (0x8003, 32, 0x52, 0, 0),
        (0x8004, 48, 0x5C, 0, 0),
        (0x8005, 64, 0x52, 0, 0),
    ]
}

fn array_data() -> Vec<u8> {
    let mut d = vec![0u8; 80];
    for (i, v) in [1u16, 2, 3].iter().enumerate() {
        put(&mut d, i * 2, &v.to_le_bytes());
    }
    put(&mut d, 8, &5u32.to_le_bytes());
    put(&mut d, 12, &2u32.to_le_bytes());
    put(&mut d, 16, &[4, 0, 5, 0, 6, 0]);
    put(&mut d, 32, &pointer(2, 0));
    put(&mut d, 40, &2u16.to_le_bytes());
    put(&mut d, 48, &1u32.to_le_bytes());
    put(&mut d, 56, &pointer(2, 4));
    d
}

#[test]
fn arrays_of_every_layout() {
    let more = [(0x13, vec![7, 0, 8, 0, 9, 0])];
    let (xml, errors) = xml_of(&single(80, array_members(), array_data(), &more));
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        xml,
        wrap(&[
            " <hash_00008001>",
            "  <Item value=\"1\" />",
            "  <Item value=\"2\" />",
            "  <Item value=\"3\" />",
            " </hash_00008001>",
            " <hash_00008002>",
            "  <Item value=\"4\" />",
            "  <Item value=\"5\" />",
            " </hash_00008002>",
            " <hash_00008003>",
            "  <Item value=\"7\" />",
            "  <Item value=\"8\" />",
            " </hash_00008003>",
            " <hash_00008004>",
            "  <Item value=\"9\" />",
            " </hash_00008004>",
            " <hash_00008005 />",
        ])
    );
}

#[test]
fn array_problems_are_errors() {
    let more = [(0x13, vec![7, 0, 8, 0, 9, 0])];
    let mut long = array_data();
    put(&mut long, 40, &100u16.to_le_bytes());
    let (_, errors) = xml_of(&single(80, array_members(), long, &more));
    assert_eq!(errors, ["hash_00008003: array outside its block"]);

    let mut null = array_data();
    put(&mut null, 32, &0u64.to_le_bytes());
    let (_, errors) = xml_of(&single(80, array_members(), null, &more));
    assert_eq!(errors, ["hash_00008003: array outside its block"]);

    let mut cut = array_members();
    cut[0].2 = 0x7F;
    let (_, errors) = xml_of(&single(80, cut, array_data(), &more));
    assert_eq!(errors.len(), 4);
    assert_eq!(errors[0], "hash_00008001: an array of type 0x7f, which is not understood");

    let mut orphan = array_members();
    orphan[3].3 = 9;
    let (_, errors) = xml_of(&single(80, orphan, array_data(), &more));
    assert_eq!(errors, ["hash_00008003: an array of type 0x00, which is not understood"]);

    let mut past_the_block = vec![0u8; 80];
    put(&mut past_the_block, 64, &9u32.to_le_bytes());
    put(&mut past_the_block, 68, &9u32.to_le_bytes());
    let members = vec![(ELEMENT, 0, 0x13, 0, 0), (0x8002, 64, 0x54, 0, 0)];
    let (_, errors) = xml_of(&single(80, members, past_the_block, &[]));
    assert_eq!(errors, ["hash_00008002: array outside its block"]);

    let members = vec![(ELEMENT, 0, 0x13, 0, 0), (0x8002, 78, 0x54, 0, 0)];
    let (_, errors) = xml_of(&single(2, members, vec![0; 80], &[]));
    assert_eq!(errors, ["hash_00008002: array outside its block"]);
}

#[test]
fn arrays_of_structs_and_of_struct_pointers() {
    let structs = vec![
        Sd {
            name: ROOT,
            size: 48,
            members: vec![
                (ELEMENT, 0, 0x05, 0, 0xB001),
                (0x9001, 0, 0x50, 0, 2),
                (ELEMENT, 0, 0x07, 0, 0),
                (0x9002, 16, 0x52, 2, 0),
            ],
        },
        Sd { name: 0xB001, size: 4, members: vec![(0x9101, 0, 0x15, 0, 0)] },
    ];
    let mut root = vec![0u8; 48];
    put(&mut root, 0, &[1, 0, 0, 0, 2, 0, 0, 0]);
    put(&mut root, 16, &pointer(2, 0));
    put(&mut root, 24, &1u16.to_le_bytes());
    let blocks = [(ROOT, root), (0x52, pointer(3, 0).to_vec()), (0xB001, vec![9, 0, 0, 0])];
    let (xml, errors) = xml_of(&file(&blocks, &structs, &[], 1));
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        xml,
        wrap(&[
            " <hash_00009001>",
            "  <Item>",
            "   <hash_00009101 value=\"1\" />",
            "  </Item>",
            "  <Item>",
            "   <hash_00009101 value=\"2\" />",
            "  </Item>",
            " </hash_00009001>",
            " <hash_00009002>",
            "  <Item type=\"hash_0000B001\">",
            "   <hash_00009101 value=\"9\" />",
            "  </Item>",
            " </hash_00009002>",
        ])
    );
}

fn map_members(kind: u8) -> Vec<M> {
    vec![(ELEMENT, 0, 0x15, 0, 0), (ELEMENT, 0, 0x15, 0, 0), (0xC001, 0, kind, 0, 1 << 16)]
}

fn pairs(pair: &[(u32, u32)]) -> Vec<u8> {
    pair.iter().flat_map(|(k, v)| [k.to_le_bytes(), v.to_le_bytes()].concat()).collect()
}

fn map_expected(items: &[(u32, u32)]) -> String {
    let mut lines = vec![" <hash_0000C001>".to_owned()];
    for (k, v) in items {
        lines.extend([
            "  <Item>".to_owned(),
            format!("   <key value=\"{k}\" />"),
            format!("   <value value=\"{v}\" />"),
            "  </Item>".to_owned(),
        ]);
    }
    lines.push(" </hash_0000C001>".to_owned());
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    wrap(&refs)
}

#[test]
fn a_sorted_map_lists_its_pairs() {
    let mut root = vec![0u8; 24];
    put(&mut root, 8, &pointer(2, 0));
    put(&mut root, 16, &2u16.to_le_bytes());
    let (xml, errors) = xml_of(&single(24, map_members(0x71), root, &[(0x100, pairs(&[(1, 10), (2, 20)]))]));
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(xml, map_expected(&[(1, 10), (2, 20)]));
}

#[test]
fn a_grouped_map_lists_its_used_places() {
    let mut root = vec![0u8; 24];
    put(&mut root, 0, &1u32.to_le_bytes());
    put(&mut root, 4, &2u32.to_le_bytes());
    put(&mut root, 8, &pointer(2, 0));
    let mut group = vec![0x80u8; 16];
    group[0] = 0;
    group[5] = 0x7F;
    group.resize(16 + 16 * 8, 0);
    put(&mut group, 16, &pairs(&[(3, 30)]));
    put(&mut group, 16 + 5 * 8, &pairs(&[(4, 40)]));
    let (xml, errors) = xml_of(&single(24, map_members(0x75), root, &[(0x100, group)]));
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(xml, map_expected(&[(3, 30), (4, 40)]));
}

#[test]
fn a_slot_map_lists_the_slots_with_a_key() {
    let mut root = vec![0u8; 24];
    put(&mut root, 0, &4u32.to_le_bytes());
    put(&mut root, 4, &2u32.to_le_bytes());
    put(&mut root, 8, &pointer(2, 0));
    let slots = pairs(&[(0, 0), (6, 60), (0, 0), (7, 70)]);
    let (xml, errors) = xml_of(&single(24, map_members(0x73), root, &[(0x100, slots)]));
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(xml, map_expected(&[(6, 60), (7, 70)]));
}

#[test]
fn map_problems_are_errors() {
    let more = [(0x100, pairs(&[(1, 10), (2, 20)]))];
    let mut root = vec![0u8; 24];
    put(&mut root, 8, &pointer(2, 0));
    put(&mut root, 16, &2u16.to_le_bytes());
    let mut no_key = map_members(0x71);
    no_key[2].4 = 9 << 16;
    assert_eq!(
        xml_of(&single(24, no_key, root.clone(), &more)).1,
        ["hash_0000C001: a map without a description of its entries"]
    );
    let mut odd = map_members(0x71);
    odd[1].2 = 0x7F;
    assert_eq!(
        xml_of(&single(24, odd, root.clone(), &more)).1,
        ["hash_0000C001: a map of types that are not understood"]
    );
    let mut many = root.clone();
    put(&mut many, 16, &500u16.to_le_bytes());
    assert_eq!(xml_of(&single(24, map_members(0x71), many, &more)).1, ["hash_0000C001: map outside its block"]);
    let mut none = vec![0u8; 24];
    let (xml, errors) = xml_of(&single(24, map_members(0x71), none.clone(), &more));
    assert!(errors.is_empty());
    assert_eq!(xml, wrap(&[" <hash_0000C001 />"]));
    put(&mut none, 4, &1u32.to_le_bytes());
    assert_eq!(xml_of(&single(24, map_members(0x73), none.clone(), &more)).1, ["hash_0000C001: map outside its block"]);
    assert_eq!(xml_of(&single(24, map_members(0x75), none, &more)).1, ["hash_0000C001: map outside its block"]);
}

#[test]
fn a_member_of_an_unknown_type_is_an_error() {
    let (xml, errors) = xml_of(&single(16, vec![(0x1234, 0, 0x7E, 0, 0)], vec![0; 16], &[]));
    assert_eq!(errors, ["hash_00001234: type 0x7e is not understood"]);
    assert_eq!(xml, wrap(&[" <error>hash_00001234: type 0x7e is not understood</error>"]));
}
