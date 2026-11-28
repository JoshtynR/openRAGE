use super::*;

pub(super) fn nm(name: &str) -> u32 {
    names::register([name]);
    joaat(name)
}

pub(super) fn entry(name: &str, offset: usize, kind: u8, key: u32) -> Entry {
    Entry { name: if name.is_empty() { ARRAYINFO } else { nm(name) }, offset, kind, key }
}

pub(super) fn info(entries: Vec<Entry>) -> StructInfo {
    StructInfo { size: 0x40, entries }
}

pub(super) fn ptr(block: u64, offset: u64) -> u64 {
    block | offset << 12
}

pub(super) fn put(d: &mut Vec<u8>, at: usize, bytes: &[u8]) {
    if d.len() < at + bytes.len() {
        d.resize(at + bytes.len(), 0);
    }
    d[at..at + bytes.len()].copy_from_slice(bytes);
}

pub(super) fn meta(structs: Vec<(&str, StructInfo)>, blocks: Vec<(&str, Vec<u8>)>) -> Meta {
    Meta {
        name: String::new(),
        root_block: 1,
        structs: structs.into_iter().map(|(n, s)| (nm(n), s)).collect(),
        enums: HashMap::new(),
        blocks: blocks.into_iter().map(|(n, data)| Block { name: nm(n), data }).collect(),
        offset_shift: 12,
    }
}

pub(super) fn single(entries: Vec<Entry>, data: Vec<u8>) -> Meta {
    meta(vec![("TS", info(entries))], vec![("TS", data)])
}

pub(super) fn lines(body: &[&str]) -> String {
    let mut s = format!("{}\n", xml::HEADER);
    for l in body {
        s.push_str(l);
        s.push('\n');
    }
    s
}
