use super::*;

/// A member of a struct: name, offset, type, index of the element member, reference.
pub(super) type M = (u32, u32, u8, u16, u32);

pub(super) struct Sd {
    pub(super) name: u32,
    pub(super) size: u32,
    pub(super) members: Vec<M>,
}

pub(super) fn section(tag: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut out = tag.to_vec();
    out.extend_from_slice(&(payload.len() as u32 + 8).to_be_bytes());
    out.extend_from_slice(payload);
    out
}

pub(super) fn lsch(structs: &[Sd]) -> Vec<u8> {
    let mut headers = Vec::new();
    let mut members = Vec::new();
    for s in structs {
        headers.extend_from_slice(&s.name.to_le_bytes());
        headers.extend_from_slice(&[0; 5]);
        headers.push(3);
        headers.extend_from_slice(&[0; 6]);
        headers.extend_from_slice(&[0xAA; 8]);
        headers.extend_from_slice(&s.size.to_le_bytes());
        headers.extend_from_slice(&[0, 0]);
        headers.extend_from_slice(&(s.members.len() as u16).to_le_bytes());
        for (name, offset, kind, index, reference) in &s.members {
            members.extend_from_slice(&name.to_le_bytes());
            members.extend_from_slice(&offset.to_le_bytes());
            members.extend_from_slice(&[*kind, 0]);
            members.extend_from_slice(&index.to_le_bytes());
            members.extend_from_slice(&reference.to_le_bytes());
        }
    }
    [headers, members].concat()
}

pub(super) fn lenm(enums: &[(u32, Vec<(i64, u32)>)]) -> Vec<u8> {
    let mut headers = Vec::new();
    let mut values = Vec::new();
    for (name, list) in enums {
        headers.extend_from_slice(&name.to_le_bytes());
        headers.extend_from_slice(&[0; 4]);
        headers.extend_from_slice(&[0xEE; 8]);
        headers.extend_from_slice(&(list.len() as u32).to_le_bytes());
        headers.extend_from_slice(&[0; 4]);
        for (value, hash) in list {
            values.extend_from_slice(&value.to_le_bytes());
            values.extend_from_slice(&hash.to_le_bytes());
            values.extend_from_slice(&[0; 4]);
        }
    }
    [headers, values].concat()
}

pub(super) fn lrsc(root: u32) -> Vec<u8> {
    let mut out = b"0DRP".to_vec();
    out.extend_from_slice(&122u32.to_le_bytes());
    out.extend_from_slice(&[0; 8]);
    out.extend_from_slice(&root.to_le_bytes());
    out
}

pub(super) fn file(blocks: &[(u32, Vec<u8>)], structs: &[Sd], enums: &[(u32, Vec<(i64, u32)>)], root: u32) -> Vec<u8> {
    let mut out = b"PSIN\0\0\0\0".to_vec();
    for (kind, data) in blocks {
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&[0xAA; 8]);
    }
    out.extend_from_slice(&[0x70; 8]);
    for (_, data) in blocks {
        out.extend_from_slice(data);
        out.resize(out.len().next_multiple_of(16), 0);
    }
    let first = out.len() as u32;
    out[4..8].copy_from_slice(&first.to_be_bytes());
    out.extend(section(b"LSCH", &lsch(structs)));
    if !enums.is_empty() {
        out.extend(section(b"LENM", &lenm(enums)));
    }
    out.extend(section(b"LRSC", &lrsc(root)));
    out
}

pub(super) fn pointer(block: u64, offset: u64) -> [u8; 8] {
    (block | offset << 20).to_le_bytes()
}

pub(super) fn n(hash: u32) -> String {
    format!("hash_{hash:08X}")
}

pub(super) const ROOT: u32 = 0xA001;

/// A file whose root block holds `data` and whose root struct has these members.
pub(super) fn single(size: u32, members: Vec<M>, data: Vec<u8>, more: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut blocks = vec![(ROOT, data)];
    blocks.extend_from_slice(more);
    file(&blocks, &[Sd { name: ROOT, size, members }], &[], 1)
}

pub(super) fn xml_of(data: &[u8]) -> (String, Vec<String>) {
    parse(data).unwrap().to_xml()
}

pub(super) fn body(lines: &[String]) -> String {
    let mut s = format!("{}\n", xml::HEADER);
    for l in lines {
        s.push_str(l);
        s.push('\n');
    }
    s
}

pub(super) fn wrap(inner: &[&str]) -> String {
    let mut lines = vec![format!("<{}>", n(ROOT))];
    lines.extend(inner.iter().map(|l| l.to_string()));
    lines.push(format!("</{}>", n(ROOT)));
    body(&lines)
}

pub(super) fn put(d: &mut Vec<u8>, at: usize, bytes: &[u8]) {
    if d.len() < at + bytes.len() {
        d.resize(at + bytes.len(), 0);
    }
    d[at..at + bytes.len()].copy_from_slice(bytes);
}
