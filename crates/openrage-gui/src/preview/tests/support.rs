use std::path::PathBuf;
use std::sync::Arc;

use rage_rpf::{ArchiveWriter, Rpf7};

use crate::browser::{Item, ItemKind, Listing, Location};
use crate::test_env::Scratch;
use crate::util::Meta;

pub(super) fn item(name: &str, kind: ItemKind) -> Item {
    Item { name: name.into(), kind, size: 0, info: String::new(), entry: None, vpath: None, mark: None, detail: None }
}

pub(super) fn listing(vpath: &str, location: Location, items: Vec<Item>) -> Listing {
    Listing { vpath: vpath.into(), origin: rage_mods::Origin::Base, location, items }
}

/// The value of the first row called `key`.
pub(super) fn value<'a>(meta: &'a Meta, key: &str) -> Option<&'a str> {
    meta.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

pub(super) fn keys(meta: &Meta) -> Vec<&str> {
    meta.iter().map(|(k, _)| k.as_str()).collect()
}

/// Writes an RPF7 archive with `files` (path, data) into the scratch folder and opens it.
pub(super) fn open_archive(dir: &Scratch, rel: &str, files: &[(&str, &[u8])]) -> (PathBuf, Arc<Rpf7>) {
    let mut writer = ArchiveWriter::new();
    for (path, data) in files {
        writer.add_file(path, data.to_vec()).expect("file added");
    }
    let path = dir.write(rel, &writer.build().expect("archive built"));
    let rpf = Rpf7::open(&path, None).expect("archive opens");
    (path, Arc::new(rpf))
}

/// A plain GTA IV image holding `entries` (name, data).
pub(super) fn write_img(dir: &Scratch, rel: &str, entries: &[(&str, &[u8])]) -> PathBuf {
    use rage_rpf::gta4_editor::{ImgEdit, commit_img};
    let names = b"a.txt\0";
    let mut out = Vec::new();
    for w in [0xA94E_2A52u32, 3, 1, (16 + names.len()) as u32] {
        out.extend(w.to_le_bytes());
    }
    out.extend(16u16.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    for w in [3u32, 0, 1] {
        out.extend(w.to_le_bytes());
    }
    out.extend(1u16.to_le_bytes());
    out.extend(2045u16.to_le_bytes());
    out.extend(names);
    out.resize(2048, 0);
    out.extend(b"abc");
    out.resize(4096, 0);
    let path = dir.write(rel, &out);
    let mut edits: Vec<ImgEdit> =
        entries.iter().map(|(name, data)| ImgEdit::Set { name: (*name).to_owned(), data: data.to_vec() }).collect();
    edits.push(ImgEdit::Remove { name: "a.txt".into() });
    commit_img(&path, None, &edits).expect("image written");
    path
}

/// A GTA IV placement file with one object.
pub(super) fn wpl_bytes() -> Vec<u8> {
    use rage_formats::wpl::{Instance, Wpl};
    let instance = Instance {
        position: [1.0, 2.0, 3.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        model_hash: 0x1234_5678,
        flags: 0,
        lod: -1,
        extra: [0, 0],
    };
    rage_formats::wpl::write(&Wpl { version: 3, instances: vec![instance], other: Vec::new(), trailing: Vec::new() })
}
