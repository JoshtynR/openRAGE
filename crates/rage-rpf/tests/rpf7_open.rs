//! Opening RPF7 archives: the header, the table of contents and every way it can be damaged.

mod common;

use common::{AES_MARKER, Item, NG_MARKER, Scratch, build, encrypt_toc_aes, entry_at, fake_keys, file, flat, set_word};
use rage_rpf::{Encryption, EntryKind, Rpf7, RpfError};

fn sample() -> Vec<u8> {
    flat(vec![file("a.txt", b"alpha")])
}

fn corrupt_reason(result: Result<Rpf7, RpfError>) -> String {
    match result {
        Err(RpfError::CorruptToc { reason, .. }) => reason,
        Err(other) => panic!("expected a corrupt table, got {other:?}"),
        Ok(_) => panic!("the archive should not open"),
    }
}

#[test]
fn a_file_shorter_than_the_header_is_empty() {
    let s = Scratch::new();
    for len in [0usize, 15] {
        match s.open("a.rpf", &vec![0u8; len]) {
            Err(RpfError::Empty(name, got)) => assert!(name.ends_with("a.rpf") && got == len as u64),
            other => panic!("{:?}", other.err()),
        }
    }
    let err = s.open("a.rpf", &[]).err().unwrap();
    assert!(err.to_string().contains("empty file (0 bytes)"));
}

#[test]
fn the_wrong_magic_is_reported_with_its_value() {
    let s = Scratch::new();
    let mut bytes = sample();
    set_word(&mut bytes, 0, 0x1234_5678);
    match s.open("a.rpf", &bytes) {
        Err(RpfError::BadMagic(_, magic)) => assert_eq!(magic, 0x1234_5678),
        other => panic!("{:?}", other.err()),
    }
    let message = s.open("a.rpf", &bytes).err().unwrap().to_string();
    assert!(message.contains("not an RPF7 archive (magic 0x12345678)"), "{message}");
}

#[test]
fn a_missing_file_is_an_io_error() {
    let s = Scratch::new();
    let err = Rpf7::open(&s.path().join("missing.rpf"), None).err().unwrap();
    assert!(matches!(err, RpfError::Io(_)));
}

#[test]
fn the_entry_count_must_be_plausible() {
    let s = Scratch::new();
    for count in [0u32, (1 << 20) + 1, u32::MAX] {
        let mut bytes = sample();
        set_word(&mut bytes, 4, count);
        assert_eq!(corrupt_reason(s.open("a.rpf", &bytes)), "implausible entry count", "{count}");
    }
}

#[test]
fn a_table_larger_than_the_file_is_rejected() {
    let s = Scratch::new();
    let mut bytes = sample();
    set_word(&mut bytes, 4, 1000);
    assert_eq!(corrupt_reason(s.open("a.rpf", &bytes)), "table of contents exceeds archive size");
    let mut bytes = sample();
    set_word(&mut bytes, 8, u32::MAX);
    assert_eq!(corrupt_reason(s.open("a.rpf", &bytes)), "table of contents exceeds archive size");
}

#[test]
fn a_truncated_table_is_corrupt() {
    let s = Scratch::new();
    let bytes = sample();
    let err = s.open("a.rpf", &bytes[..40]).err().unwrap();
    assert!(matches!(err, RpfError::CorruptToc { .. }), "{err:?}");
}

#[test]
fn the_root_must_be_a_directory() {
    let s = Scratch::new();
    let bytes = build(&[file("root.txt", b"x")]);
    assert_eq!(corrupt_reason(s.open("a.rpf", &bytes)), "root entry is not a directory");
}

#[test]
fn a_binary_entry_has_an_encryption_flag_of_zero_or_one() {
    let s = Scratch::new();
    let mut bytes = sample();
    set_word(&mut bytes, entry_at(1) + 12, 2);
    assert_eq!(corrupt_reason(s.open("a.rpf", &bytes)), "invalid binary entry encryption flag");
    set_word(&mut bytes, entry_at(1) + 12, 1);
    let rpf = s.open("a.rpf", &bytes).unwrap();
    assert!(matches!(rpf.entry(1).kind, EntryKind::Binary { encrypted: true, .. }));
}

#[test]
fn directory_ranges_must_stay_inside_the_table() {
    let s = Scratch::new();
    for (first, count) in [(0u32, 1u32), (1, 5), (2, 1), (u32::MAX, 2), (1, u32::MAX)] {
        let bytes = build(&[Item::Dir { name: "", first, count }, file("a", b"x")]);
        assert_eq!(corrupt_reason(s.open("a.rpf", &bytes)), "directory range out of bounds", "{first} {count}");
    }
}

#[test]
fn a_child_claimed_twice_is_rejected() {
    let s = Scratch::new();
    let shared = build(&[
        Item::Dir { name: "", first: 1, count: 2 },
        Item::Dir { name: "one", first: 3, count: 1 },
        Item::Dir { name: "two", first: 3, count: 1 },
        file("x", b"x"),
    ]);
    assert_eq!(corrupt_reason(s.open("a.rpf", &shared)), "cyclic or shared directory entries");
    let cycle = build(&[Item::Dir { name: "", first: 1, count: 1 }, Item::Dir { name: "loop", first: 1, count: 1 }]);
    assert_eq!(corrupt_reason(s.open("a.rpf", &cycle)), "cyclic or shared directory entries");
}

#[test]
fn directories_are_linked_to_their_parents() {
    let s = Scratch::new();
    let bytes = build(&[
        Item::Dir { name: "", first: 1, count: 1 },
        Item::Dir { name: "d", first: 2, count: 1 },
        file("f.txt", b"x"),
    ]);
    let rpf = s.open("a.rpf", &bytes).unwrap();
    assert_eq!(rpf.entry(0).parent, None);
    assert_eq!(rpf.entry(1).parent, Some(0));
    assert_eq!(rpf.entry(2).parent, Some(1));
    assert_eq!(rpf.path_of(2), "d/f.txt");
    assert_eq!(rpf.path_of(Rpf7::ROOT), "");
    assert_eq!(rpf.children(1).collect::<Vec<_>>(), [2]);
    assert_eq!(rpf.children(2).count(), 0, "a file has no children");
    assert_eq!(rpf.find_child(Rpf7::ROOT, "D"), Some(1));
    assert_eq!(rpf.find_child(Rpf7::ROOT, "f.txt"), None);
}

#[test]
fn names_are_read_up_to_the_nul_and_missing_names_are_empty() {
    let s = Scratch::new();
    let mut bytes = flat(vec![file("a.txt", b"x")]);
    set_word(&mut bytes, 8, 16);
    bytes[entry_at(1)..entry_at(1) + 2].copy_from_slice(&0x7000u16.to_le_bytes());
    let rpf = s.open("a.rpf", &bytes).unwrap();
    assert_eq!(rpf.entry(1).name, "");
    assert_eq!(rpf.entry(0).name, "");
}

#[test]
fn names_that_are_not_utf8_are_decoded_lossily() {
    let s = Scratch::new();
    let mut bytes = flat(vec![file("axb", b"x")]);
    let names_at = 16 + 2 * 16;
    bytes[names_at + 2] = 0xFF;
    let rpf = s.open("a.rpf", &bytes).unwrap();
    assert_eq!(rpf.entry(1).name, "a\u{fffd}b");
}

#[test]
fn the_archive_reports_its_name_size_and_path() {
    let s = Scratch::new();
    let bytes = sample();
    let rpf = s.open("Sub.RPF", &bytes).unwrap();
    assert_eq!(rpf.name(), "Sub.RPF");
    assert_eq!(rpf.size(), bytes.len() as u64);
    assert!(rpf.display_path().ends_with("Sub.RPF"));
    assert_eq!(rpf.encryption(), Encryption::Open);
    assert_eq!(rpf.entries().len(), 2);
}

#[test]
fn the_encryption_marker_decides_the_encryption() {
    let s = Scratch::new();
    let mut bytes = sample();
    set_word(&mut bytes, 12, 0);
    assert_eq!(s.open("a.rpf", &bytes).unwrap().encryption(), Encryption::None);
}

#[test]
fn encrypted_tables_need_keys() {
    let s = Scratch::new();
    for marker in [AES_MARKER, NG_MARKER, 0x1234_5678] {
        let mut bytes = sample();
        set_word(&mut bytes, 12, marker);
        let err = s.open("a.rpf", &bytes).err().unwrap();
        assert!(matches!(err, RpfError::KeysRequired(_)), "{marker:#x}: {err:?}");
        assert!(err.to_string().contains("no keys are loaded"));
    }
}

#[test]
fn an_aes_table_is_decrypted_with_the_aes_key() {
    let s = Scratch::new();
    let key = [0x33u8; 32];
    let mut bytes = flat(vec![file("a.txt", b"alpha"), file("b.txt", b"beta")]);
    encrypt_toc_aes(&mut bytes, &key);
    let path = s.write("a.rpf", &bytes);
    let rpf = Rpf7::open(&path, Some(fake_keys(key, [0; 4]))).unwrap();
    assert_eq!(rpf.encryption(), Encryption::Aes);
    let names: Vec<&str> = rpf.entries().iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["", "a.txt", "b.txt"]);
    assert_eq!(rpf.read(rpf.find_child(Rpf7::ROOT, "b.txt").unwrap()).unwrap(), b"beta");
    let wrong = Rpf7::open(&path, Some(fake_keys([0x44; 32], [0; 4])));
    assert!(wrong.is_err(), "the wrong key does not give a table");
}

#[test]
fn an_ng_table_is_decrypted_with_the_ng_key_of_the_archive() {
    let s = Scratch::new();
    // With empty tables every decrypted block is the last round key: a single root directory.
    let root_dir = [0u32, 0x7FFF_FF00, 1, 0];
    let keys = fake_keys([1; 32], root_dir);
    for marker in [NG_MARKER, 0x1234_5678] {
        let mut bytes = Vec::new();
        for w in [0x5250_4637u32, 1, 16, marker] {
            bytes.extend(w.to_le_bytes());
        }
        bytes.extend([0xAAu8; 32]);
        let path = s.write("n.rpf", &bytes);
        let rpf = Rpf7::open(&path, Some(keys.clone())).unwrap();
        assert_eq!(rpf.entries().len(), 1);
        assert!(rpf.entry(0).is_dir());
        let expected = if marker == NG_MARKER { Encryption::Ng } else { Encryption::Unknown(marker) };
        assert_eq!(rpf.encryption(), expected);
    }
}

#[test]
fn a_large_resource_size_is_read_from_the_scattered_header() {
    let s = Scratch::new();
    let mut stored = vec![0u8; 64];
    stored[7] = 0x40;
    stored[14] = 0x01;
    stored[5] = 0x02;
    stored[2] = 0x03;
    let bytes = flat(vec![Item::Resource {
        name: "big.ytd",
        stored,
        flags: (0x2000_0001, 0x3000_0001),
        size_field: Some(0xFF_FFFF),
    }]);
    let rpf = s.open("a.rpf", &bytes).unwrap();
    assert!(matches!(rpf.entry(1).kind, EntryKind::Resource { size: 0x0302_0140, .. }));
    assert_eq!(rpf.entry(1).size(), 0x0302_0140);
}
