//! Reading GTA IV archives (IMG3, RPF2, RPF3) made by hand, and what damaged ones report.

mod common;

use std::sync::Arc;

use common::Scratch;
use common::gta4::{Item, img_file, img_resource, img3, package, package_flat};
use rage_core::hash::joaat;
use rage_crypto::Gta4Key;
use rage_resource::{rsc5_flags_for, write_rsc5};
use rage_rpf::vfs::{self, Node};
use rage_rpf::{Gta4Archive, Gta4EntryKind, Gta4Format, RpfError};

fn open(s: &Scratch, name: &str, bytes: &[u8]) -> Result<Gta4Archive, RpfError> {
    Gta4Archive::open(&s.write(name, bytes), None)
}

fn zlib(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(data).unwrap();
    z.finish().unwrap()
}

fn corrupt_reason(r: Result<Gta4Archive, RpfError>) -> String {
    match r {
        Err(RpfError::CorruptToc { reason, .. }) => reason,
        Err(other) => panic!("expected a corrupt table, got {other:?}"),
        Ok(_) => panic!("should not open"),
    }
}

fn set_word(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn an_image_lists_its_files_with_sizes_and_kinds() {
    let s = Scratch::new();
    let img =
        open(&s, "a.img", &img3(&[img_file("one.txt", b"first"), img_file("Two.dat", &vec![7u8; 5000])])).unwrap();
    assert_eq!(img.format(), Gta4Format::Img3);
    assert_eq!(img.format().name(), "IMG3");
    assert_eq!(img.display_name(), "a.img");
    assert!(img.path().ends_with("a.img"));
    assert!(!img.is_encrypted());
    assert_eq!((img.len(), img.is_empty()), (3, false));
    assert_eq!(img.children(Gta4Archive::ROOT), 1..3);
    let two = img.find_child(Gta4Archive::ROOT, "TWO.DAT").unwrap();
    assert_eq!(img.entry(two).name, "Two.dat");
    assert_eq!(img.entry(two).size(), 5000);
    assert!(!img.entry(two).is_dir());
    assert_eq!(img.read(two).unwrap(), vec![7u8; 5000]);
    assert_eq!(img.entry(two).resource_type(), None);
    assert_eq!(img.entry(two).resource_sizes(), None);
    assert_eq!(img.audio_hash_of(two), None);
    assert!(img.entries().len() == 3);
}

#[test]
fn an_image_without_files_is_empty() {
    let s = Scratch::new();
    let img = open(&s, "e.img", &img3(&[])).unwrap();
    assert!(img.is_empty());
    assert_eq!(img.children(Gta4Archive::ROOT), 1..1);
}

#[test]
fn a_declared_size_larger_than_the_blocks_is_cut_to_them() {
    let s = Scratch::new();
    let mut f = img_file("big.bin", b"abc");
    f.size_word = Some(1_000_000);
    let img = open(&s, "a.img", &img3(&[f])).unwrap();
    assert_eq!(img.entry(1).size(), 2048);
    assert_eq!(img.read(1).unwrap().len(), 2048);
}

#[test]
fn image_resources_keep_their_type_and_header() {
    let s = Scratch::new();
    let (flags, sys, gfx) = rsc5_flags_for(300, 700, 0);
    let rsc = write_rsc5(110, flags, &vec![1; sys], &vec![2; gfx]).unwrap();
    let img = open(&s, "a.img", &img3(&[img_resource("car.wdr", 110, flags, &rsc)])).unwrap();
    let e = img.entry(1);
    assert_eq!(e.resource_type(), Some(110));
    assert_eq!(e.resource_sizes(), Some((sys, gfx)));
    assert!(matches!(e.kind, Gta4EntryKind::Resource { stored: 2048, .. }));
    let data = img.read(1).unwrap();
    assert_eq!(&data[..4], b"RSC\x05");
    assert!(data.len() >= rsc.len());
}

#[test]
fn an_image_resource_is_inflated_into_its_segments() {
    let s = Scratch::new();
    let (flags, sys, gfx) = rsc5_flags_for(300, 700, 0);
    let rsc = write_rsc5(110, flags, &vec![1; sys], &vec![2; gfx]).unwrap();
    let img = open(&s, "a.img", &img3(&[img_resource("car.wdr", 110, flags, &rsc)])).unwrap();
    let res = img.read_resource(1).unwrap();
    assert_eq!((res.version, res.system, res.graphics), (110, vec![1; sys], vec![2; gfx]));
}

#[test]
fn a_resource_that_is_not_rsc5_is_a_bad_resource() {
    let s = Scratch::new();
    let img = open(&s, "a.img", &img3(&[img_resource("x.wdr", 110, 0, b"not rsc5")])).unwrap();
    match img.read_resource(1) {
        Err(RpfError::BadResource { path, reason }) => {
            assert!(path.ends_with("a.img/x.wdr"), "{path}");
            assert_eq!(reason, "not an RSC5 resource");
        }
        other => panic!("{:?}", other.err()),
    }
}

#[test]
fn damaged_image_headers_are_reported() {
    let s = Scratch::new();
    let good = img3(&[img_file("a.txt", b"x")]);
    let mut v = good.clone();
    set_word(&mut v, 4, 4);
    assert!(corrupt_reason(open(&s, "a.img", &v)).contains("unsupported IMG version 4"));
    let mut v = good.clone();
    set_word(&mut v, 8, 5);
    assert!(corrupt_reason(open(&s, "a.img", &v)).contains("5 entries in a"));
    let mut v = good.clone();
    set_word(&mut v, 8, 1 << 21);
    set_word(&mut v, 12, 1 << 30);
    assert!(corrupt_reason(open(&s, "a.img", &v)).contains("entries in a"));
    let mut v = img3(&[img_file("a.txt", b"x"), img_file("b.txt", b"y")]);
    set_word(&mut v, 12, 32);
    assert_eq!(corrupt_reason(open(&s, "a.img", &v)), "names are missing");
}

#[test]
fn an_entry_beyond_the_end_of_the_file_is_out_of_bounds() {
    let s = Scratch::new();
    let mut v = img3(&[img_file("a.txt", b"x")]);
    set_word(&mut v, 20 + 8, 10_000);
    match open(&s, "a.img", &v) {
        Err(RpfError::OutOfBounds { entry, .. }) => assert_eq!(entry, "a.txt"),
        other => panic!("{:?}", other.err()),
    }
}

#[test]
fn an_unknown_image_needs_a_key_and_a_foreign_file_is_not_an_archive() {
    let s = Scratch::new();
    let err = open(&s, "a.img", &[0x42; 64]).err().unwrap();
    assert!(matches!(err, RpfError::KeysRequired(_)), "{err:?}");
    let missing = Gta4Archive::open(&s.path().join("nope.img"), None).err().unwrap();
    assert!(matches!(missing, RpfError::Io(_)));
    let short = open(&s, "short.img", &[1, 2, 3]).err().unwrap();
    assert!(matches!(short, RpfError::Io(_)));
}

#[test]
fn archives_are_recognised_by_their_header() {
    let s = Scratch::new();
    let img = s.write("a.img", &img3(&[img_file("a", b"x")]));
    assert!(Gta4Archive::file_is_gta4(&img));
    assert!(Gta4Archive::file_is_gta4(&s.write("p.rpf", &package_flat(false, vec![]))));
    assert!(Gta4Archive::file_is_gta4(&s.write("q.rpf", &package_flat(true, vec![]))));
    let mut encrypted = vec![0x55u8; 20];
    encrypted[16..18].copy_from_slice(&16u16.to_le_bytes());
    assert!(Gta4Archive::file_is_gta4(&s.write("enc.IMG", &encrypted)));
    assert!(!Gta4Archive::file_is_gta4(&s.write("enc.bin", &encrypted)));
    encrypted[16] = 17;
    assert!(!Gta4Archive::file_is_gta4(&s.write("other.img", &encrypted)));
    assert!(!Gta4Archive::file_is_gta4(&s.write("tiny.img", b"RPF2")));
    assert!(!Gta4Archive::file_is_gta4(&s.path().join("missing.img")));
}

#[test]
fn only_img_and_rpf_names_are_archive_candidates() {
    assert!(rage_rpf::gta4::is_archive_name("A.IMG"));
    assert!(rage_rpf::gta4::is_archive_name("x.rpf"));
    assert!(!rage_rpf::gta4::is_archive_name("x.rpf.bak"));
    assert!(!rage_rpf::gta4::is_archive_name("img"));
}

fn sample_package() -> Vec<u8> {
    package(
        false,
        &[
            Item::Dir { name: "", first: 1, count: 3 },
            Item::File { name: "a.txt", data: b"alpha".to_vec() },
            Item::Dir { name: "Sub", first: 4, count: 2 },
            Item::Packed { name: "z.txt", stored: zlib(&b"zeta ".repeat(40)), size: 200 },
            Item::File { name: "in.txt", data: b"inner".to_vec() },
            Item::Resource { name: "t.wtd", data: b"RSC\x05....".to_vec(), rtype: 8, flags: 0x1000 },
        ],
    )
}

#[test]
fn a_package_has_folders_files_packed_files_and_resources() {
    let s = Scratch::new();
    let rpf = open(&s, "p.rpf", &sample_package()).unwrap();
    assert_eq!(rpf.format(), Gta4Format::Rpf2);
    assert_eq!(rpf.format().name(), "RPF2");
    let sub = rpf.find_child(Gta4Archive::ROOT, "sub").unwrap();
    assert!(rpf.entry(sub).is_dir());
    assert_eq!(rpf.entry(sub).size(), 0);
    let inner = rpf.find_child(sub, "IN.TXT").unwrap();
    assert_eq!(rpf.entry_path(inner), "Sub/in.txt");
    assert_eq!(rpf.read(inner).unwrap(), b"inner");
    let packed = rpf.find_child(Gta4Archive::ROOT, "z.txt").unwrap();
    assert_eq!(rpf.entry(packed).size(), 200);
    assert_eq!(rpf.read(packed).unwrap(), b"zeta ".repeat(40));
    let res = rpf.find_child(sub, "t.wtd").unwrap();
    assert_eq!(rpf.entry(res).resource_type(), Some(8));
    assert!(matches!(rpf.read(Gta4Archive::ROOT), Err(RpfError::NotFound(m)) if m.contains("is a folder")));
    assert_eq!(rpf.entry_path(Gta4Archive::ROOT), "");
}

#[test]
fn a_packed_file_with_damaged_data_is_an_inflate_error() {
    let s = Scratch::new();
    let rpf = open(
        &s,
        "p.rpf",
        &package_flat(false, vec![Item::Packed { name: "z.txt", stored: vec![1, 2, 3, 4, 5, 6, 7, 8], size: 100 }]),
    )
    .unwrap();
    match rpf.read(1) {
        Err(RpfError::Inflate { entry, .. }) => assert_eq!(entry, "z.txt"),
        other => panic!("{:?}", other.err()),
    }
}

#[test]
fn damaged_package_tables_are_reported() {
    let s = Scratch::new();
    let good = sample_package();
    let mut v = good.clone();
    set_word(&mut v, 8, 0);
    assert!(corrupt_reason(open(&s, "p.rpf", &v)).contains("0 entries in a"));
    let mut v = good.clone();
    set_word(&mut v, 4, 16);
    assert!(corrupt_reason(open(&s, "p.rpf", &v)).contains("entries in a 16-byte table"));
    let mut v = good.clone();
    set_word(&mut v, 4, 1 << 27);
    assert!(corrupt_reason(open(&s, "p.rpf", &v)).contains("entries in a"));
    let mut v = good.clone();
    set_word(&mut v, 0x800 + 16 + 8, 0x8000_0000);
    assert!(corrupt_reason(open(&s, "p.rpf", &v)).contains("folder 1 lists entries 0.."));
    let mut v = good.clone();
    set_word(&mut v, 0x800 + 12, 9);
    assert!(corrupt_reason(open(&s, "p.rpf", &v)).contains("lists entries 1..10"));
}

#[test]
fn the_first_entry_of_a_package_must_be_a_folder() {
    let s = Scratch::new();
    let bytes = package(false, &[Item::File { name: "x", data: b"x".to_vec() }]);
    assert_eq!(corrupt_reason(open(&s, "p.rpf", &bytes)), "the first entry is not a folder");
}

#[test]
fn two_folders_may_not_list_the_same_entry() {
    let s = Scratch::new();
    let bytes = package(
        false,
        &[
            Item::Dir { name: "", first: 1, count: 2 },
            Item::Dir { name: "a", first: 3, count: 1 },
            Item::Dir { name: "b", first: 3, count: 1 },
            Item::File { name: "x", data: b"x".to_vec() },
        ],
    );
    assert!(corrupt_reason(open(&s, "p.rpf", &bytes)).contains("entry 3 is listed by more than one folder"));
}

#[test]
fn package_data_beyond_the_file_is_out_of_bounds() {
    let s = Scratch::new();
    let mut bytes = package_flat(false, vec![Item::File { name: "x.bin", data: b"x".to_vec() }]);
    set_word(&mut bytes, 0x800 + 16 + 8, 0x10_0000);
    assert!(matches!(open(&s, "p.rpf", &bytes), Err(RpfError::OutOfBounds { entry, .. }) if entry == "x.bin"));
}

#[test]
fn encrypted_packages_need_the_key() {
    let s = Scratch::new();
    let mut toc_encrypted = package_flat(false, vec![]);
    set_word(&mut toc_encrypted, 16, 1);
    assert!(matches!(open(&s, "a.rpf", &toc_encrypted), Err(RpfError::KeysRequired(_))));
    let mut data_encrypted = package_flat(false, vec![Item::File { name: "x", data: b"x".to_vec() }]);
    set_word(&mut data_encrypted, 20, 1);
    let rpf = open(&s, "b.rpf", &data_encrypted).unwrap();
    assert!(matches!(rpf.read(1), Err(RpfError::KeysRequired(_))));
    assert!(Gta4Key::new([0; 32]).is_none());
}

#[test]
fn audio_packages_hold_name_hashes_not_names() {
    let s = Scratch::new();
    let rpf = open(
        &s,
        "a.rpf",
        &package_flat(
            true,
            vec![
                Item::File { name: "general", data: b"snd".to_vec() },
                Item::File { name: "other", data: b"x".to_vec() },
            ],
        ),
    )
    .unwrap();
    assert_eq!(rpf.format(), Gta4Format::Rpf3);
    assert_eq!(rpf.format().name(), "RPF3");
    let by_hash = format!("{:08x}", joaat("general"));
    assert_eq!(rpf.entry(1).name, by_hash);
    assert_eq!(rpf.audio_hash_of(1), Some(joaat("general")));
    assert_eq!(rpf.audio_hash_of(Gta4Archive::ROOT), Some(0));
    assert_eq!(rpf.find_child(Gta4Archive::ROOT, "general"), Some(1));
    assert_eq!(rpf.find_child(Gta4Archive::ROOT, "GENERAL"), Some(1));
    assert_eq!(rpf.find_child(Gta4Archive::ROOT, &by_hash), Some(1));
    assert_eq!(rpf.find_child(Gta4Archive::ROOT, "missing"), None);
    assert_eq!(rpf.read(1).unwrap(), b"snd");
}

#[test]
fn audio_names_are_eight_hex_digits_or_a_hashed_name() {
    assert_eq!(rage_rpf::gta4::audio_hash("061b65da"), 0x061b_65da);
    assert_eq!(rage_rpf::gta4::audio_hash("FFFFFFFF"), 0xFFFF_FFFF);
    assert_eq!(rage_rpf::gta4::audio_hash("general"), joaat("general"));
    assert_eq!(rage_rpf::gta4::audio_hash("GENERAL"), joaat("general"));
    assert_eq!(rage_rpf::gta4::audio_hash("0123456g"), joaat("0123456g"));
    assert_eq!(rage_rpf::gta4::audio_hash("abc"), joaat("abc"));
    assert_eq!(rage_rpf::gta4::audio_hash(""), 0);
}

#[test]
fn paths_resolve_into_images_and_packages_through_the_file_system() {
    let s = Scratch::new();
    s.write("pc/data/maps.img", &img3(&[img_file("area.ide", b"objs\nend\n")]));
    s.write("pc/pack.rpf", &sample_package());
    let root = s.path();
    match vfs::resolve(root, "PC/data/MAPS.IMG/area.ide", None).unwrap() {
        Node::Gta4File(archive, id) => assert_eq!(archive.read(id).unwrap(), b"objs\nend\n"),
        _ => panic!("expected a file of an image"),
    }
    assert!(matches!(vfs::resolve(root, "pc/data/maps.img", None).unwrap(), Node::Gta4Dir(_, 0)));
    assert!(matches!(vfs::resolve(root, "pc/pack.rpf/sub", None).unwrap(), Node::Gta4Dir(_, _)));
    match vfs::resolve(root, "pc/pack.rpf/Sub/in.txt", None).unwrap() {
        Node::Gta4File(archive, id) => assert_eq!(archive.read(id).unwrap(), b"inner"),
        _ => panic!("expected a file of a package"),
    }
    assert!(matches!(vfs::resolve(root, "pc/pack.rpf/missing", None), Err(RpfError::NotFound(_))));
    assert!(matches!(vfs::resolve(root, "pc/pack.rpf/a.txt/deeper", None), Err(RpfError::NotFound(_))));
}

#[test]
fn walking_a_package_lists_every_entry_with_its_path() {
    let s = Scratch::new();
    let rpf = open(&s, "p.rpf", &sample_package()).unwrap();
    let mut seen = Vec::new();
    vfs::walk_gta4(&rpf, Gta4Archive::ROOT, "", &mut |id, path| seen.push((id, path.to_owned())));
    let paths: Vec<&str> = seen.iter().map(|(_, p)| p.as_str()).collect();
    assert_eq!(paths, ["a.txt", "Sub", "Sub/in.txt", "Sub/t.wtd", "z.txt"]);
    let mut under = Vec::new();
    let sub = rpf.find_child(Gta4Archive::ROOT, "sub").unwrap();
    vfs::walk_gta4(&rpf, sub, "prefix", &mut |_, path| under.push(path.to_owned()));
    assert_eq!(under, ["prefix/in.txt", "prefix/t.wtd"]);
}

#[test]
fn a_file_object_is_shared_between_reads() {
    let s = Scratch::new();
    let archive = Arc::new(open(&s, "p.rpf", &sample_package()).unwrap());
    let a = Arc::clone(&archive);
    let handle = std::thread::spawn(move || a.read(1).unwrap());
    assert_eq!(archive.read(1).unwrap(), b"alpha");
    assert_eq!(handle.join().unwrap(), b"alpha");
}
