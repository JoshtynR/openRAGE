//! Plain (unencrypted) GTA IV archives made by hand.
#![allow(dead_code)]

use rage_core::hash::joaat;

fn words(out: &mut Vec<u8>, w: &[u32]) {
    w.iter().for_each(|x| out.extend_from_slice(&x.to_le_bytes()));
}

pub struct ImgFile {
    pub name: &'static str,
    pub data: Vec<u8>,
    /// Type word of a resource; 0 for a plain file.
    pub resource_type: u32,
    /// Declared size word; the data length for a plain file, flags for a resource.
    pub size_word: Option<u32>,
}

pub fn img_file(name: &'static str, data: &[u8]) -> ImgFile {
    ImgFile { name, data: data.to_vec(), resource_type: 0, size_word: None }
}

pub fn img_resource(name: &'static str, rtype: u32, flags: u32, data: &[u8]) -> ImgFile {
    ImgFile { name, data: data.to_vec(), resource_type: rtype, size_word: Some(flags | 0xC000_0000) }
}

/// An IMG3 with every file on its own 2048-byte blocks.
pub fn img3(files: &[ImgFile]) -> Vec<u8> {
    let names: Vec<u8> = files.iter().flat_map(|f| f.name.bytes().chain([0])).collect();
    let toc_len = files.len() * 16 + names.len();
    let first_block = (20 + toc_len).div_ceil(2048);
    let mut out = Vec::new();
    words(&mut out, &[0xA94E_2A52, 3, files.len() as u32, toc_len as u32]);
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    let mut block = first_block;
    for f in files {
        let blocks = f.data.len().div_ceil(2048).max(1);
        words(&mut out, &[f.size_word.unwrap_or(f.data.len() as u32), f.resource_type, block as u32]);
        out.extend_from_slice(&(blocks as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        block += blocks;
    }
    out.extend_from_slice(&names);
    out.resize(first_block * 2048, 0);
    for f in files {
        out.extend_from_slice(&f.data);
        out.resize(out.len().div_ceil(2048).max(1) * 2048, 0);
    }
    out
}

pub enum Item {
    Dir {
        name: &'static str,
        first: u32,
        count: u32,
    },
    File {
        name: &'static str,
        data: Vec<u8>,
    },
    /// Stored zlib data; `size` is the inflated size.
    Packed {
        name: &'static str,
        stored: Vec<u8>,
        size: u32,
    },
    Resource {
        name: &'static str,
        data: Vec<u8>,
        rtype: u8,
        flags: u32,
    },
}

/// An RPF2 (`rpf3` false: names) or RPF3 (name hashes) package; data starts at 0x1000, 0x800 apart.
pub fn package(rpf3: bool, items: &[Item]) -> Vec<u8> {
    let mut names = Vec::new();
    let mut toc = Vec::new();
    let mut body = Vec::new();
    for item in items {
        let (Item::Dir { name, .. }
        | Item::File { name, .. }
        | Item::Packed { name, .. }
        | Item::Resource { name, .. }) = item;
        let w0 = if rpf3 {
            joaat(name)
        } else {
            let at = names.len() as u32;
            names.extend_from_slice(name.as_bytes());
            names.push(0);
            at
        };
        let mut place = |data: &[u8]| -> u32 {
            let at = 0x1000 + body.len() as u32;
            body.extend_from_slice(data);
            body.resize(body.len().div_ceil(0x800) * 0x800, 0);
            at
        };
        match item {
            Item::Dir { first, count, .. } => words(&mut toc, &[w0, 0, 0x8000_0000 | first, *count]),
            Item::File { data, .. } => {
                let at = place(data);
                words(&mut toc, &[w0, data.len() as u32, at, data.len() as u32]);
            }
            Item::Packed { stored, size, .. } => {
                let at = place(stored);
                words(&mut toc, &[w0, *size, at, stored.len() as u32 | 0x4000_0000]);
            }
            Item::Resource { data, rtype, flags, .. } => {
                let at = place(data);
                words(&mut toc, &[w0, data.len() as u32, at | *rtype as u32, flags | 0xC000_0000]);
            }
        }
    }
    let mut table = toc;
    table.extend_from_slice(&names);
    table.resize(table.len().div_ceil(16) * 16, 0);
    let mut out = if rpf3 { b"RPF3".to_vec() } else { b"RPF2".to_vec() };
    words(&mut out, &[table.len() as u32, items.len() as u32, 0, 0, 0]);
    out.resize(0x800, 0);
    out.extend_from_slice(&table);
    out.resize(0x1000, 0);
    out.extend_from_slice(&body);
    out
}

/// Root folder with `files` as its children.
pub fn package_flat(rpf3: bool, files: Vec<Item>) -> Vec<u8> {
    let mut items = vec![Item::Dir { name: "", first: 1, count: files.len() as u32 }];
    items.extend(files);
    package(rpf3, &items)
}
