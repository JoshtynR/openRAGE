//! Reading entries: stored and compressed files, resources, raw copies and nested archives.

mod common;

use common::{Item, Scratch, build, deflate, encrypt_toc_aes, entry_at, fake_keys, file, flat, set_word};
use rage_resource::builder::{Builder, Segment};
use rage_rpf::{Encryption, EntryKind, RawEntry, Rpf7, RpfError};

fn compressed(name: &'static str, data: &[u8]) -> Item {
    Item::File { name, data: data.to_vec(), compress: true, flag: 0 }
}

fn id(rpf: &Rpf7, name: &str) -> usize {
    rpf.find_child(Rpf7::ROOT, name).unwrap()
}

fn rsc7_file() -> Vec<u8> {
    let mut b = Builder::new();
    let root = b.add(Segment::System, vec![9u8; 64]);
    let gfx = b.add(Segment::Graphics, vec![7u8; 100]);
    b.pointer(root, 0, gfx, 0);
    b.build(0x2C).unwrap()
}

#[test]
fn a_stored_file_is_read_as_it_is() {
    let s = Scratch::new();
    let rpf = s.open("a.rpf", &flat(vec![file("a.bin", b"stored bytes")])).unwrap();
    assert_eq!(rpf.read(1).unwrap(), b"stored bytes");
    assert_eq!(rpf.entry(1).size(), 12);
    assert_eq!(rpf.entry(1).kind_label(), "file");
}

#[test]
fn a_compressed_file_is_inflated() {
    let s = Scratch::new();
    let data = b"compress me ".repeat(100);
    let rpf = s.open("a.rpf", &flat(vec![compressed("a.txt", &data)])).unwrap();
    assert!(matches!(rpf.entry(1).kind, EntryKind::Binary { stored_size, .. } if stored_size > 0));
    assert_eq!(rpf.read(1).unwrap(), data);
}

#[test]
fn an_inflated_file_is_cut_at_its_declared_size() {
    let s = Scratch::new();
    let mut bytes = flat(vec![compressed("a.txt", &b"0123456789".repeat(10))]);
    set_word(&mut bytes, entry_at(1) + 8, 25);
    let rpf = s.open("a.rpf", &bytes).unwrap();
    assert_eq!(rpf.read(1).unwrap(), b"0123456789012345678901234");
}

#[test]
fn damaged_compressed_data_is_an_inflate_error_naming_the_entry() {
    let s = Scratch::new();
    let mut bytes = flat(vec![file("bad.txt", &[0x07, 0, 0, 0])]);
    bytes[entry_at(1) + 2] = 4;
    set_word(&mut bytes, entry_at(1) + 8, 100);
    let rpf = s.open("a.rpf", &bytes).unwrap();
    match rpf.read(1) {
        Err(RpfError::Inflate { entry, .. }) => assert_eq!(entry, "bad.txt"),
        other => panic!("{:?}", other.err()),
    }
}

#[test]
fn data_outside_the_archive_is_out_of_bounds() {
    let s = Scratch::new();
    let mut bytes = flat(vec![file("a.bin", b"x")]);
    bytes[entry_at(1) + 5..entry_at(1) + 8].copy_from_slice(&[0xFF, 0xFF, 0x3F]);
    let rpf = s.open("a.rpf", &bytes).unwrap();
    match rpf.read(1) {
        Err(RpfError::OutOfBounds { entry, .. }) => assert_eq!(entry, "a.bin"),
        other => panic!("{:?}", other.err()),
    }
    let message = rpf.read(1).err().unwrap().to_string();
    assert!(message.contains("a.bin: entry data lies outside the archive"), "{message}");
}

#[test]
fn a_file_larger_than_the_archive_is_out_of_bounds() {
    let s = Scratch::new();
    let mut bytes = flat(vec![file("a.bin", b"x")]);
    set_word(&mut bytes, entry_at(1) + 8, u32::MAX);
    let rpf = s.open("a.rpf", &bytes).unwrap();
    assert!(matches!(rpf.read(1), Err(RpfError::OutOfBounds { .. })));
}

#[test]
fn a_directory_cannot_be_read() {
    let s = Scratch::new();
    let rpf = s.open("a.rpf", &flat(vec![file("a.bin", b"x")])).unwrap();
    assert!(matches!(rpf.read(Rpf7::ROOT), Err(RpfError::NotFound(_))));
    assert!(matches!(rpf.read_raw_entry(Rpf7::ROOT), Err(RpfError::NotFound(_))));
    assert_eq!(rpf.entry(Rpf7::ROOT).size(), 0);
    assert_eq!(rpf.entry(Rpf7::ROOT).kind_label(), "dir");
}

#[test]
fn an_encrypted_file_needs_keys_and_is_decrypted_by_the_archive_kind() {
    let s = Scratch::new();
    let key = [0x21u8; 32];
    let mut plain = vec![0xAB; 16];
    plain.extend(b"tail");
    let mut cipher = plain.clone();
    rage_crypto::encrypt_aes(&mut cipher, &key);
    let mut bytes = flat(vec![Item::File { name: "e.bin", data: cipher, compress: false, flag: 1 }]);
    encrypt_toc_aes(&mut bytes, &key);
    let path = s.write("aes.rpf", &bytes);
    let rpf = Rpf7::open(&path, Some(fake_keys(key, [0; 4]))).unwrap();
    assert_eq!(rpf.encryption(), Encryption::Aes);
    assert_eq!(rpf.read(1).unwrap(), plain);
}

#[test]
fn an_encrypted_file_in_an_open_archive_goes_through_ng() {
    let s = Scratch::new();
    let last_round = [0x0403_0201, 0x0807_0605, 0x0C0B_0A09, 0x100F_0E0D];
    let bytes = flat(vec![Item::File { name: "e.bin", data: vec![0x55; 40], compress: false, flag: 1 }]);
    let path = s.write("open.rpf", &bytes);
    let keyless = Rpf7::open(&path, None).unwrap();
    assert!(matches!(keyless.read(1), Err(RpfError::KeysRequired(_))));
    let rpf = Rpf7::open(&path, Some(fake_keys([0; 32], last_round))).unwrap();
    let block: Vec<u8> = (1..=16).collect();
    let out = rpf.read(1).unwrap();
    assert_eq!(out.len(), 40);
    assert_eq!(out[..16], block[..]);
    assert_eq!(out[16..32], block[..]);
    assert_eq!(out[32..], [0x55; 8], "the part after the last full block stays");
}

#[test]
fn resources_are_exported_with_a_standalone_header() {
    let s = Scratch::new();
    let mut stored = vec![0xEE; 16];
    stored.extend(deflate(b"page data"));
    let bytes = flat(vec![Item::Resource {
        name: "a.ytd",
        stored: stored.clone(),
        flags: (0x2800_0004, 0x3000_0000),
        size_field: None,
    }]);
    let rpf = s.open("a.rpf", &bytes).unwrap();
    let e = rpf.entry(1);
    assert_eq!(e.kind_label(), "resource");
    assert_eq!(e.resource_version(), Some(0x23));
    assert_eq!(e.resource_page_sizes(), Some((0x2000, 0)));
    assert_eq!(e.size(), stored.len() as u64);
    let out = rpf.read(1).unwrap();
    assert_eq!(&out[..4], b"RSC7");
    assert_eq!(u32::from_le_bytes(out[4..8].try_into().unwrap()), 0x23);
    assert_eq!(u32::from_le_bytes(out[8..12].try_into().unwrap()), 0x2800_0004);
    assert_eq!(u32::from_le_bytes(out[12..16].try_into().unwrap()), 0x3000_0000);
    assert_eq!(out[16..], stored[16..]);
    assert_eq!(rpf.read_resource_pages(1).unwrap(), b"page data");
}

#[test]
fn only_resources_have_versions_and_page_sizes() {
    let s = Scratch::new();
    let rpf = s.open("a.rpf", &flat(vec![file("a.bin", b"x")])).unwrap();
    assert_eq!(rpf.entry(1).resource_version(), None);
    assert_eq!(rpf.entry(1).resource_page_sizes(), None);
}

#[test]
fn a_resource_shorter_than_its_header_is_out_of_bounds() {
    let s = Scratch::new();
    let bytes = flat(vec![Item::Resource { name: "a.ytd", stored: vec![1; 8], flags: (0, 0), size_field: None }]);
    let rpf = s.open("a.rpf", &bytes).unwrap();
    assert!(matches!(rpf.read(1), Err(RpfError::OutOfBounds { .. })));
}

#[test]
fn scripts_are_stored_encrypted_and_need_keys() {
    let s = Scratch::new();
    let bytes = flat(vec![Item::Resource { name: "a.ysc", stored: vec![3; 64], flags: (0, 0), size_field: None }]);
    let rpf = s.open("a.rpf", &bytes).unwrap();
    assert!(matches!(rpf.read(1), Err(RpfError::KeysRequired(_))));
}

#[test]
fn resource_pages_of_a_damaged_resource_cannot_be_inflated() {
    let s = Scratch::new();
    let mut stored = vec![0u8; 16];
    stored.extend([0x07, 0x00, 0x00, 0x00]);
    let bytes = flat(vec![Item::Resource { name: "a.ytd", stored, flags: (0x2000_0004, 0), size_field: None }]);
    let rpf = s.open("a.rpf", &bytes).unwrap();
    assert!(matches!(rpf.read_resource_pages(1), Err(RpfError::Inflate { .. })));
}

#[test]
fn a_resource_is_split_into_its_memory_segments() {
    let s = Scratch::new();
    let file_bytes = rsc7_file();
    let flags = (
        u32::from_le_bytes(file_bytes[8..12].try_into().unwrap()),
        u32::from_le_bytes(file_bytes[12..16].try_into().unwrap()),
    );
    let mut stored = vec![0u8; 16];
    stored.extend_from_slice(&file_bytes[16..]);
    let bytes = flat(vec![Item::Resource { name: "a.ydr", stored, flags, size_field: None }]);
    let rpf = s.open("a.rpf", &bytes).unwrap();
    let res = rpf.read_resource(1).unwrap();
    assert_eq!(res.version, 0x2C);
    assert_eq!(res.system[8..64], [9u8; 56]);
    assert_eq!(res.graphics[..100], [7u8; 100]);
}

#[test]
fn a_resource_whose_pages_do_not_match_its_flags_is_a_bad_resource() {
    let s = Scratch::new();
    let mut stored = vec![0u8; 16];
    stored.extend(deflate(b"short"));
    let bytes = flat(vec![Item::Resource { name: "a.ydr", stored, flags: (0x0800_0004, 0), size_field: None }]);
    let rpf = s.open("a.rpf", &bytes).unwrap();
    match rpf.read_resource(1) {
        Err(RpfError::BadResource { path, reason }) => {
            assert!(path.ends_with("a.rpf/a.ydr"), "{path}");
            assert!(reason.contains("page flags describe"), "{reason}");
        }
        other => panic!("{:?}", other.err()),
    }
}

#[test]
fn only_resources_can_be_read_as_resources() {
    let s = Scratch::new();
    let rpf = s.open("a.rpf", &flat(vec![file("a.bin", b"x")])).unwrap();
    match rpf.read_resource(1) {
        Err(RpfError::NotFound(m)) => assert!(m.contains("a.bin is not a resource"), "{m}"),
        other => panic!("{:?}", other.err()),
    }
}

#[test]
fn raw_entries_keep_their_stored_form() {
    let s = Scratch::new();
    let data = b"raw raw raw raw ".repeat(20);
    let mut stored = vec![5u8; 16];
    stored.extend(deflate(b"x"));
    let bytes = flat(vec![
        compressed("c.txt", &data),
        file("p.bin", b"plain"),
        Item::Resource { name: "r.ytd", stored: stored.clone(), flags: (1, 2), size_field: None },
    ]);
    let rpf = s.open("a.rpf", &bytes).unwrap();
    match rpf.read_raw_entry(id(&rpf, "c.txt")).unwrap() {
        RawEntry::Binary { data: d, compressed, size, encrypted } => {
            assert_eq!(d, deflate(&data));
            assert_eq!((compressed, size, encrypted), (true, data.len() as u32, false));
        }
        other => panic!("{other:?}"),
    }
    match rpf.read_raw_entry(id(&rpf, "p.bin")).unwrap() {
        RawEntry::Binary { data, compressed, size, .. } => {
            assert_eq!((data.as_slice(), compressed, size), (&b"plain"[..], false, 5))
        }
        other => panic!("{other:?}"),
    }
    match rpf.read_raw_entry(id(&rpf, "r.ytd")).unwrap() {
        RawEntry::Resource { data, system_flags, graphics_flags } => {
            assert_eq!((data, system_flags, graphics_flags), (stored, 1, 2))
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn raw_aes_encrypted_entries_cannot_be_moved() {
    let s = Scratch::new();
    let key = [9u8; 32];
    let mut bytes = flat(vec![Item::File { name: "e.bin", data: vec![1; 16], compress: false, flag: 1 }]);
    encrypt_toc_aes(&mut bytes, &key);
    let rpf = Rpf7::open(&s.write("a.rpf", &bytes), Some(fake_keys(key, [0; 4]))).unwrap();
    match rpf.read_raw_entry(1) {
        Err(RpfError::NotAnArchive(m)) => assert!(m.contains("AES-encrypted entry"), "{m}"),
        other => panic!("{:?}", other.err()),
    }
}

fn nested(inner: &[u8], outer_name: &'static str) -> Vec<u8> {
    flat(vec![file(outer_name, inner)])
}

#[test]
fn a_nested_archive_opens_inside_its_parent() {
    let s = Scratch::new();
    let inner = flat(vec![file("deep.txt", b"deep")]);
    let rpf = s.open("outer.rpf", &nested(&inner, "inner.rpf")).unwrap();
    assert!(rpf.entry(1).is_archive());
    assert_eq!(rpf.entry(1).kind_label(), "rpf");
    let child = rpf.open_child(1).unwrap();
    assert_eq!(child.name(), "inner.rpf");
    assert!(child.display_path().ends_with("outer.rpf/inner.rpf"), "{}", child.display_path());
    assert_eq!(child.size(), inner.len() as u64);
    assert_eq!(child.read(child.find_child(Rpf7::ROOT, "deep.txt").unwrap()).unwrap(), b"deep");
}

#[test]
fn archives_nest_through_several_levels() {
    let s = Scratch::new();
    let level1 = nested(&flat(vec![file("deep.txt", b"three")]), "c.rpf");
    let level2 = nested(&level1, "b.rpf");
    let top = s.open("a.rpf", &nested(&level2, "x.rpf")).unwrap();
    let c = top.open_child(1).unwrap().open_child(1).unwrap().open_child(1).unwrap();
    assert!(c.display_path().ends_with("a.rpf/x.rpf/b.rpf/c.rpf"), "{}", c.display_path());
    assert_eq!(c.read(1).unwrap(), b"three");
}

#[test]
fn only_stored_unencrypted_rpf_files_open_as_archives() {
    let s = Scratch::new();
    let inner = flat(vec![file("deep.txt", b"deep")]);
    let rpf = s
        .open(
            "a.rpf",
            &flat(vec![
                file("not-archive.bin", &inner),
                Item::File { name: "packed.rpf", data: inner.clone(), compress: true, flag: 0 },
                Item::File { name: "locked.rpf", data: inner.clone(), compress: false, flag: 1 },
                file("empty.rpf", b""),
                file("dir-like", b"x"),
            ]),
        )
        .unwrap();
    for name in ["not-archive.bin", "packed.rpf", "locked.rpf"] {
        let err = rpf.open_child(id(&rpf, name)).err().unwrap();
        assert!(matches!(err, RpfError::NotAnArchive(ref p) if p == name), "{name}: {err:?}");
    }
    assert!(matches!(rpf.open_child(id(&rpf, "empty.rpf")), Err(RpfError::Empty(_, 0))));
    assert!(matches!(rpf.open_child(Rpf7::ROOT), Err(RpfError::NotAnArchive(_))));
}

#[test]
fn a_nested_archive_that_is_not_an_archive_fails_to_open() {
    let s = Scratch::new();
    let rpf = s.open("a.rpf", &nested(&[0x41; 64], "junk.rpf")).unwrap();
    assert!(matches!(rpf.open_child(1), Err(RpfError::BadMagic(..))));
}

#[test]
fn a_nested_archive_at_the_very_start_is_refused() {
    let s = Scratch::new();
    let inner = flat(vec![file("deep.txt", b"deep")]);
    let mut bytes = nested(&inner, "inner.rpf");
    bytes[entry_at(1) + 5..entry_at(1) + 8].fill(0);
    let rpf = s.open("a.rpf", &bytes).unwrap();
    assert!(matches!(rpf.open_child(1), Err(RpfError::NotAnArchive(_))));
}

#[test]
fn a_nested_archive_reaching_past_the_end_is_refused() {
    let s = Scratch::new();
    let inner = flat(vec![file("deep.txt", b"deep")]);
    let mut bytes = nested(&inner, "inner.rpf");
    let too_long = bytes.len() as u32;
    set_word(&mut bytes, entry_at(1) + 8, too_long);
    let rpf = s.open("a.rpf", &bytes).unwrap();
    assert!(matches!(rpf.open_child(1), Err(RpfError::NotAnArchive(_))));
}

#[test]
fn a_nested_archive_pointing_back_at_the_whole_archive_is_not_followed_into_a_loop() {
    let s = Scratch::new();
    let mut archive = flat(vec![file("deep.txt", b"x")]);
    for _ in 0..rage_rpf::MAX_NESTING + 2 {
        archive = nested(&archive, "x.rpf");
    }
    let top = s.open("a.rpf", &archive).unwrap();
    let mut current = top;
    let mut depth = 0;
    loop {
        match current.open_child(1) {
            Ok(next) => {
                current = next;
                depth += 1;
            }
            Err(RpfError::TooDeep(message)) => {
                assert!(message.contains("x.rpf"), "{message}");
                break;
            }
            Err(other) => panic!("{other:?}"),
        }
    }
    assert_eq!(depth, rage_rpf::MAX_NESTING as usize);
}

#[test]
fn a_directory_tree_is_walked_with_paths() {
    let s = Scratch::new();
    let bytes = build(&[
        Item::Dir { name: "", first: 1, count: 2 },
        Item::Dir { name: "data", first: 3, count: 1 },
        file("top.txt", b"t"),
        file("inner.xml", b"i"),
    ]);
    let rpf = s.open("a.rpf", &bytes).unwrap();
    assert_eq!(rpf.path_of(3), "data/inner.xml");
    assert_eq!(rpf.path_of(2), "top.txt");
}
