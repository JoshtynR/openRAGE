//! The process-wide names of audio packages. One test only: the registry is shared by every test of this file.

mod common;

use std::collections::HashMap;
use std::sync::Arc;

use common::Scratch;
use common::gta4::{Item, package_flat};
use rage_core::hash::joaat;
use rage_rpf::Gta4Archive;
use rage_rpf::gta4::{add_audio_names, set_audio_names};

#[test]
fn registered_names_replace_the_hash_in_audio_packages() {
    let s = Scratch::new();
    let bytes = package_flat(
        true,
        vec![Item::File { name: "general", data: b"1".to_vec() }, Item::File { name: "ambient", data: b"2".to_vec() }],
    );
    let path = s.write("a.rpf", &bytes);
    let names_of =
        |archive: &Gta4Archive| -> Vec<String> { (1..archive.len()).map(|i| archive.entry(i).name.clone()).collect() };
    let hex = |name: &str| format!("{:08x}", joaat(name));

    set_audio_names(None);
    let plain = Gta4Archive::open(&path, None).unwrap();
    assert_eq!(names_of(&plain), [hex("general"), hex("ambient")]);

    let mut known = HashMap::new();
    known.insert(joaat("general"), "general".to_owned());
    set_audio_names(Some(Arc::new(known)));
    let named = Gta4Archive::open(&path, None).unwrap();
    assert_eq!(names_of(&named), ["general".to_owned(), hex("ambient")]);

    add_audio_names(&["Ambient".to_owned(), "general".to_owned()]);
    let more = Gta4Archive::open(&path, None).unwrap();
    assert_eq!(names_of(&more), ["general".to_owned(), "ambient".to_owned()], "added names are kept in lower case");
    assert_eq!(more.find_child(Gta4Archive::ROOT, "AMBIENT"), Some(2));

    set_audio_names(None);
    add_audio_names(&["solo".to_owned()]);
    let only_new = Gta4Archive::open(&path, None).unwrap();
    assert_eq!(names_of(&only_new), [hex("general"), hex("ambient")]);
    set_audio_names(None);
}
