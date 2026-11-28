use super::support::{M, ROOT, Sd, body, file, n, pointer, put, single, wrap, xml_of};
use super::*;

#[test]
fn every_scalar_type_is_written_as_a_value() {
    let cases: Vec<(u8, Vec<u8>, &str)> = vec![
        (0x01, vec![1], "true"),
        (0x01, vec![0], "false"),
        (0x10, vec![0xFE], "-2"),
        (0x11, vec![200], "200"),
        (0x12, (-300i16).to_le_bytes().to_vec(), "-300"),
        (0x13, 60000u16.to_le_bytes().to_vec(), "60000"),
        (0x20, 0x3C00u16.to_le_bytes().to_vec(), "1"),
        (0x14, (-5i32).to_le_bytes().to_vec(), "-5"),
        (0x15, 4_000_000_000u32.to_le_bytes().to_vec(), "4000000000"),
        (0x21, 2.5f32.to_le_bytes().to_vec(), "2.5"),
        (0x4A, 0xABu32.to_le_bytes().to_vec(), "0x000000AB"),
        (0x4B, 0xABu32.to_le_bytes().to_vec(), "0x000000AB"),
        (0x4D, 0xABu32.to_le_bytes().to_vec(), "0x000000AB"),
        (0x16, (-9i64).to_le_bytes().to_vec(), "-9"),
        (0x08, 7i64.to_le_bytes().to_vec(), "7"),
        (0x17, u64::MAX.to_le_bytes().to_vec(), "18446744073709551615"),
        (0x4F, 0xABu64.to_le_bytes().to_vec(), "0x00000000000000AB"),
    ];
    let mut data = Vec::new();
    let mut members = Vec::new();
    let mut expected = Vec::new();
    for (i, (kind, bytes, text)) in cases.iter().enumerate() {
        let name = 0x1000 + i as u32;
        put(&mut data, i * 16, bytes);
        members.push((name, i as u32 * 16, *kind, 0, 0));
        expected.push(format!(" <{} value=\"{text}\" />", n(name)));
    }
    let size = data.len() as u32 + 8;
    data.resize(size as usize, 0);
    let (xml, errors) = xml_of(&single(size, members, data, &[]));
    assert!(errors.is_empty(), "{errors:?}");
    let refs: Vec<&str> = expected.iter().map(String::as_str).collect();
    assert_eq!(xml, wrap(&refs));
}

#[test]
fn vectors_matrices_and_fixed_strings() {
    let floats = |v: &[f32]| v.iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<u8>>();
    let mut data = Vec::new();
    put(&mut data, 0, &floats(&[1.0, 2.0]));
    put(&mut data, 16, &floats(&[1.0, 2.0, 3.0]));
    put(&mut data, 32, &floats(&[1.0, 2.0, 3.0, 4.0]));
    let identity: Vec<f32> = (0..16).map(|i| if i % 5 == 0 { 1.0 } else { 0.0 }).collect();
    put(&mut data, 48, &floats(&identity));
    put(&mut data, 112, b"fixed\0xyz");
    put(&mut data, 128, &[0; 16]);
    let members = vec![
        (0x2001, 0, 0x30, 0, 0),
        (0x2002, 16, 0x32, 0, 0),
        (0x2003, 32, 0x31, 0, 0),
        (0x2004, 32, 0x34, 0, 0),
        (0x2005, 48, 0x36, 0, 0),
        (0x2006, 112, 0x40, 0, 9),
        (0x2007, 128, 0x40, 0, 4),
    ];
    let (xml, errors) = xml_of(&single(144, members, data, &[]));
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        xml,
        wrap(&[
            " <hash_00002001 x=\"1\" y=\"2\" />",
            " <hash_00002002 x=\"1\" y=\"2\" z=\"3\" />",
            " <hash_00002003 x=\"1\" y=\"2\" z=\"3\" w=\"4\" />",
            " <hash_00002004 x=\"1\" y=\"2\" z=\"3\" w=\"4\" />",
            " <hash_00002005>",
            "  1 0 0 0",
            "  0 1 0 0",
            "  0 0 1 0",
            "  0 0 0 1",
            " </hash_00002005>",
            " <hash_00002006>fixed</hash_00002006>",
            " <hash_00002007 />",
        ])
    );
}

#[test]
fn members_outside_the_file_are_errors() {
    let kinds = [0x01u8, 0x13, 0x15, 0x17, 0x30, 0x36, 0x40, 0x60, 0x64, 0x62, 0x68];
    let members: Vec<M> = kinds.iter().enumerate().map(|(i, k)| (0x3000 + i as u32, 4000, *k, 0, 8)).collect();
    let (xml, errors) = xml_of(&single(16, members, vec![0; 16], &[]));
    let expected: Vec<String> =
        (0..kinds.len()).map(|i| format!("{}: outside the file", n(0x3000 + i as u32))).collect();
    assert_eq!(errors, expected);
    assert_eq!(xml.matches("<error>").count(), kinds.len());
}

#[test]
fn enums_flags_and_unknown_values() {
    let mut data = Vec::new();
    put(&mut data, 0, &[2]);
    put(&mut data, 16, &[7]);
    put(&mut data, 32, &9u16.to_le_bytes());
    put(&mut data, 48, &(-1i32).to_le_bytes());
    put(&mut data, 64, &0b1001u32.to_le_bytes());
    put(&mut data, 80, &(-3i64).to_le_bytes());
    put(&mut data, 96, &(-2i32).to_le_bytes());
    put(&mut data, 112, &[1]);
    let members = vec![
        (0x4001, 0, 0x60, 0, 0xE001),
        (0x4002, 16, 0x63, 0, 0xE001),
        (0x4003, 32, 0x64, 0, 0xE001),
        (0x4004, 48, 0x62, 0, 0xE001),
        (0x4005, 64, 0x65, 0, 0xE001),
        (0x4006, 80, 0x68, 0, 0xE001),
        (0x4007, 96, 0x62, 0, 0xE001),
        (0x4008, 112, 0x60, 0, 0xE777),
    ];
    let enums = vec![(0xE001, vec![(2, 0xBEEF), (9, 0xCAFE), (4_294_967_295, 0xF00D), (0, 0xB001), (-3, 0xD00D)])];
    let f = file(
        &[(ROOT, {
            let mut d = data.clone();
            d.resize(128, 0);
            d
        })],
        &[Sd { name: ROOT, size: 128, members }],
        &enums,
        1,
    );
    let (xml, errors) = xml_of(&f);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        xml,
        wrap(&[
            " <hash_00004001 value=\"hash_0000BEEF\" />",
            " <hash_00004002 value=\"7\" />",
            " <hash_00004003 value=\"hash_0000CAFE\" />",
            " <hash_00004004 value=\"hash_0000F00D\" />",
            " <hash_00004005 value=\"hash_0000B001 bit3\" />",
            " <hash_00004006 value=\"hash_0000D00D\" />",
            " <hash_00004007 value=\"-2\" />",
            " <hash_00004008 value=\"1\" />",
        ])
    );
}

#[test]
fn strings_inline_behind_pointers_and_unterminated() {
    let mut data = Vec::new();
    put(&mut data, 0, &pointer(2, 0));
    put(&mut data, 16, b"inline-text");
    put(&mut data, 31, &[0x80 | 11]);
    put(&mut data, 32, &pointer(2, 6));
    put(&mut data, 48, &pointer(3, 0));
    put(&mut data, 64, &[0; 16]);
    put(&mut data, 80, &pointer(2, 4000));
    let members = vec![
        (0x5001, 0, 0x42, 0, 0),
        (0x5002, 16, 0x44, 0, 0),
        (0x5003, 32, 0x44, 0, 0),
        (0x5004, 48, 0x42, 0, 0),
        (0x5005, 64, 0x42, 0, 0),
        (0x5006, 80, 0x42, 0, 0),
    ];
    let more = [(0x10, b"hello\0world\0".to_vec()), (0x10, b"no end".to_vec())];
    let (xml, errors) = xml_of(&single(96, members, data, &more));
    assert_eq!(errors, ["hash_00005004: a string without an end"]);
    assert_eq!(
        xml,
        wrap(&[
            " <hash_00005001>hello</hash_00005001>",
            " <hash_00005002>inline-text</hash_00005002>",
            " <hash_00005003>world</hash_00005003>",
            " <error>hash_00005004: a string without an end</error>",
            " <hash_00005005 />",
            " <hash_00005006 />",
        ])
    );
}

fn nested_structs() -> Vec<Sd> {
    vec![
        Sd {
            name: ROOT,
            size: 48,
            members: vec![(0x6001, 0, 0x05, 0, 0xB001), (0x6002, 16, 0x07, 0, 0), (0x6003, 32, 0x07, 0, 0)],
        },
        Sd { name: 0xB001, size: 4, members: vec![(0x6101, 0, 0x15, 0, 0)] },
        Sd { name: 0xB002, size: 0, members: vec![(ELEMENT, 0, 0x15, 0, 0)] },
    ]
}

#[test]
fn structs_inline_through_pointers_and_empty_ones() {
    let mut root = vec![0u8; 48];
    put(&mut root, 0, &5u32.to_le_bytes());
    put(&mut root, 16, &pointer(2, 0));
    put(&mut root, 32, &pointer(3, 0));
    let blocks = [(ROOT, root), (0xB001, 77u32.to_le_bytes().to_vec()), (0xB002, vec![0; 16])];
    let (xml, errors) = xml_of(&file(&blocks, &nested_structs(), &[], 1));
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        xml,
        wrap(&[
            " <hash_00006001>",
            "  <hash_00006101 value=\"5\" />",
            " </hash_00006001>",
            " <hash_00006002 type=\"hash_0000B001\">",
            "  <hash_00006101 value=\"77\" />",
            " </hash_00006002>",
            " <hash_00006003 type=\"hash_0000B002\" />",
        ])
    );
}

#[test]
fn a_null_pointer_to_a_struct_is_an_empty_element() {
    let blocks = [(ROOT, vec![0u8; 48])];
    let (xml, errors) = xml_of(&file(&blocks, &nested_structs(), &[], 1));
    assert!(errors.is_empty(), "{errors:?}");
    assert!(xml.contains(" <hash_00006002 />\n <hash_00006003 />\n"), "{xml}");
}

#[test]
fn struct_problems_are_errors() {
    let mut root = vec![0u8; 48];
    put(&mut root, 16, &pointer(2, 0));
    let blocks = [(ROOT, root), (0xDEAD, vec![0; 16])];
    let (_, errors) = xml_of(&file(&blocks, &nested_structs(), &[], 1));
    assert_eq!(errors, ["hash_00006002: struct hash_0000DEAD is not described in this file"]);

    // A struct whose size runs past the end of the file.
    let big = vec![Sd { name: ROOT, size: 100_000, members: vec![] }];
    let (xml, errors) = xml_of(&file(&[(ROOT, vec![0; 16])], &big, &[], 1));
    assert_eq!(errors, [format!("{}: outside the file", n(ROOT))]);
    assert_eq!(xml, body(&[format!("<error>{}: outside the file</error>", n(ROOT))]));

    // A pointer that leads back to the struct that holds it.
    let mut again = vec![0u8; 48];
    put(&mut again, 16, &pointer(1, 0));
    let (_, errors) = xml_of(&file(&[(ROOT, again)], &nested_structs(), &[], 1));
    assert_eq!(errors, ["hash_00006002: refers back to itself"]);
}

#[test]
fn a_chain_of_pointers_stops_at_the_depth_limit() {
    let links = Sd { name: ROOT, size: 16, members: vec![(0x7001, 0, 0x07, 0, 0)] };
    let blocks: Vec<(u32, Vec<u8>)> = (1..=70u64)
        .map(|i| {
            let mut d = vec![0u8; 16];
            if i < 70 {
                put(&mut d, 0, &pointer(i + 1, 0));
            }
            (ROOT, d)
        })
        .collect();
    let (xml, errors) = xml_of(&file(&blocks, &[links], &[], 1));
    assert_eq!(errors, ["hash_00007001: refers back to itself"]);
    assert_eq!(xml.matches("type=\"hash_0000A001\"").count(), 64);
}
