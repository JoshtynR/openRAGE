use super::support::{ROOT, Sd, file, pointer, section, single};
use super::*;

#[test]
fn damaged_containers_are_errors() {
    let message = |data: &[u8]| parse(data).unwrap_err().to_string();
    assert_eq!(message(b""), "invalid PSIN file: no LSCH section");
    assert_eq!(message(b"PSIN\0\0\0\x08XXXX"), "invalid PSIN file: no LSCH section");
    let good = single(16, vec![(0x1234, 0, 0x15, 0, 0)], vec![0; 16], &[]);
    assert!(parse(&good).is_ok());

    let mut tail = good.clone();
    tail.extend_from_slice(b"TAIL");
    assert_eq!(message(&tail), "invalid PSIN file: truncated section");
    let mut small = good.clone();
    small.extend_from_slice(b"TAIL\0\0\0\x04");
    assert_eq!(message(&small), "invalid PSIN file: the file is cut off inside a section");
    let mut cut = good.clone();
    cut.extend_from_slice(b"TAIL\0\0\x01\0");
    assert_eq!(message(&cut), "invalid PSIN file: the file is cut off inside a section");

    let mut bad_count = good.clone();
    let first = u32::from_be_bytes(good[4..8].try_into().unwrap()) as usize;
    bad_count[first + 8 + 30] = 9;
    assert_eq!(message(&bad_count), "invalid PSIN file: no struct count fills LSCH");

    let blocks = [(ROOT, vec![0; 16])];
    let structs = [Sd { name: ROOT, size: 16, members: vec![] }];
    assert_eq!(message(&file(&blocks, &structs, &[], 0)), "invalid PSIN file: the root is not a struct block");
    assert_eq!(message(&file(&blocks, &structs, &[], 5)), "invalid PSIN file: the root is not a struct block");
    assert_eq!(
        message(&file(&[(0x55, vec![0; 16])], &structs, &[], 1)),
        "invalid PSIN file: the root is not a struct block"
    );

    let mut no_root = file(&blocks, &structs, &[], 1);
    let at = no_root.len() - 20;
    no_root[at..at + 4].copy_from_slice(b"XXXX");
    assert_eq!(message(&no_root), "invalid PSIN file: no root (LRSC section)");

    let mut no_end = b"PSIN\0\0\0\x18".to_vec();
    no_end.extend_from_slice(&[1, 0, 0, 0, 0, 0, 0, 0, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA]);
    no_end.extend(section(b"LSCH", &[]));
    assert_eq!(message(&no_end), "invalid PSIN file: block table without end");

    let mut big_block = file(&blocks, &structs, &[], 1);
    big_block[12..16].copy_from_slice(&0x1000u32.to_le_bytes());
    assert_eq!(message(&big_block), "invalid PSIN file: a block ends after the first section");
}

#[test]
fn the_block_table_must_be_complete() {
    let mut data = b"PSIN\0\0\0\x20".to_vec();
    data.extend_from_slice(&0x10u32.to_le_bytes());
    data.extend_from_slice(&[0; 20]);
    data.extend(section(b"LSCH", &[]));
    assert_eq!(parse(&data).unwrap_err().to_string(), "invalid PSIN file: block table cut off");
}

#[test]
fn an_enum_section_must_fill_its_headers() {
    let blocks = [(ROOT, vec![0; 16])];
    let structs = [Sd { name: ROOT, size: 16, members: vec![] }];
    let mut data = file(&blocks, &structs, &[(1, vec![(1, 2)])], 1);
    let lenm_at = data.windows(4).position(|w| w == b"LENM").unwrap();
    data[lenm_at + 8 + 16] = 7;
    assert_eq!(parse(&data).unwrap_err().to_string(), "invalid PSIN file: no enum count fills LENM");
}

#[test]
fn an_empty_struct_section_has_no_structs() {
    assert_eq!(header_count(&[], 32, 16, 30, false), Some(0));
    assert_eq!(header_count(&[0; 31], 32, 16, 30, false), None);
    let mut two = vec![0u8; 32 + 32 + 16];
    two[30] = 1;
    assert_eq!(header_count(&two, 32, 16, 30, false), Some(2));
    assert_eq!(header_count(&[0; 24], 24, 16, 16, true), Some(1));
}

#[test]
fn sizes_and_alignments_of_member_types() {
    let psin = Psin {
        data: &[],
        structs: HashMap::from([(7, Struct { size: 24, align: 4, members: vec![] })]),
        enums: HashMap::new(),
        blocks: vec![],
        root: 1,
    };
    let m = |kind, reference| Member { name: 0, offset: 0, kind, index: 0, reference };
    let sizes = [
        (0x01, 1),
        (0x63, 1),
        (0x13, 2),
        (0x64, 2),
        (0x21, 4),
        (0x65, 4),
        (0x17, 8),
        (0x42, 8),
        (0x32, 12),
        (0x44, 16),
        (0x5C, 16),
        (0x71, 24),
        (0x36, 64),
    ];
    for (kind, size) in sizes {
        assert_eq!(psin.size_of(&m(kind, 0)), Some(size), "kind {kind:#x}");
    }
    assert_eq!(psin.size_of(&m(0x05, 7)), Some(24));
    assert_eq!(psin.size_of(&m(0x05, 8)), None);
    assert_eq!(psin.size_of(&m(0x40, 9)), Some(9));
    assert_eq!(psin.size_of(&m(0x7E, 0)), None);
    assert_eq!(psin.align_of(&m(0x05, 7)), 4);
    assert_eq!(psin.align_of(&m(0x05, 8)), 8);
    assert_eq!(psin.align_of(&m(0x34, 0)), 16);
    assert_eq!(psin.align_of(&m(0x32, 0)), 4);
    assert_eq!(psin.align_of(&m(0x40, 3)), 1);
    assert_eq!(psin.align_of(&m(0x13, 0)), 2);
    assert_eq!(psin.align_of(&m(0x17, 0)), 8);
    assert_eq!(psin.map_layout(&m(0x15, 0), &m(0x17, 0), 4, 8), (8, 16));
    assert_eq!(psin.map_layout(&m(0x15, 0), &m(0x15, 0), 4, 4), (4, 8));
}

#[test]
fn pointers_blocks_and_strings_are_looked_up_in_the_block_table() {
    let data = b"abc\0defgh";
    let psin = Psin {
        data,
        structs: HashMap::new(),
        enums: HashMap::new(),
        blocks: vec![(0x10, 0, 4), (0x20, 4, 5)],
        root: 1,
    };
    assert_eq!(psin.block_end(0), Some(4));
    assert_eq!(psin.block_end(5), Some(9));
    assert_eq!(psin.block_end(9), None);
    assert_eq!(psin.string_at(0, 4), Some("abc".to_owned()));
    assert_eq!(psin.string_at(4, 9), None);
    assert_eq!(psin.string_at(0, 100), None);
    let at = |block: u64, offset: u64| {
        let mut d = pointer(block, offset).to_vec();
        d.resize(16, 0);
        Psin {
            data: Box::leak(d.into_boxed_slice()),
            ..Psin { data, structs: HashMap::new(), enums: HashMap::new(), blocks: psin.blocks.clone(), root: 1 }
        }
    };
    assert_eq!(at(2, 3).pointer(0), Some((0x20, 7, 9)));
    assert_eq!(at(1, 0).pointer(0), Some((0x10, 0, 4)));
    assert_eq!(at(0, 0).pointer(0), None);
    assert_eq!(at(3, 0).pointer(0), None);
    assert_eq!(at(2, 5).pointer(0), None);
}

#[test]
fn half_floats_of_every_class() {
    assert_eq!(half(0x0001), 2f32.powi(-24));
    assert_eq!(half(0x03FF), 1023.0 / 1024.0 * 2f32.powi(-14));
    assert_eq!(half(0x7C00), f32::INFINITY);
    assert_eq!(half(0xFC00), f32::NEG_INFINITY);
    assert!(half(0x7E00).is_nan());
    assert!(half(0x8000).is_sign_negative() && half(0x8000) == 0.0);
    assert_eq!(half(0x7BFF), 65504.0);
}
