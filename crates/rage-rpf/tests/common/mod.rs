//! A scratch folder and a hand-made RPF7 builder for the integration tests.
#![allow(dead_code)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use flate2::Compression;
use flate2::write::DeflateEncoder;
use rage_crypto::{GtaVKeys, encrypt_aes};
use rage_rpf::Rpf7;

pub mod gta4;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

pub const AES_MARKER: u32 = 0x0FFF_FFF9;
pub const NG_MARKER: u32 = 0x0FEF_FFFF;

pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new() -> Self {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rage-rpf-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Writes `data` at `rel` (parts split at `/`), creating folders.
    pub fn write(&self, rel: &str, data: &[u8]) -> PathBuf {
        let mut path = self.0.clone();
        rel.split('/').for_each(|p| path.push(p));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, data).unwrap();
        path
    }

    pub fn open(&self, rel: &str, data: &[u8]) -> Result<Rpf7, rage_rpf::RpfError> {
        Rpf7::open(&self.write(rel, data), None)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub enum Item {
    Dir {
        name: &'static str,
        first: u32,
        count: u32,
    },
    /// `flag` is the last word of the entry (1 marks an encrypted file).
    File {
        name: &'static str,
        data: Vec<u8>,
        compress: bool,
        flag: u32,
    },
    /// `stored` is the whole stored resource, header included.
    Resource {
        name: &'static str,
        stored: Vec<u8>,
        flags: (u32, u32),
        size_field: Option<u32>,
    },
}

pub fn file(name: &'static str, data: &[u8]) -> Item {
    Item::File { name, data: data.to_vec(), compress: false, flag: 0 }
}

pub fn deflate(data: &[u8]) -> Vec<u8> {
    let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
    enc.write_all(data).unwrap();
    enc.finish().unwrap()
}

/// Builds an archive with an unencrypted ("OPEN") table; entry 0 should be the root directory.
pub fn build(items: &[Item]) -> Vec<u8> {
    let mut names = Vec::new();
    let mut name_offsets = Vec::new();
    for item in items {
        let (Item::Dir { name, .. } | Item::File { name, .. } | Item::Resource { name, .. }) = item;
        name_offsets.push(names.len() as u32);
        names.extend_from_slice(name.as_bytes());
        names.push(0);
    }
    while names.len() % 16 != 0 {
        names.push(0);
    }
    let data_start = (16 + items.len() * 16 + names.len()).div_ceil(512) * 512;
    let mut data_area = Vec::new();
    let mut entries = Vec::new();
    for (item, &name_off) in items.iter().zip(&name_offsets) {
        let mut e = [0u8; 16];
        let mut place = |bytes: &[u8]| -> u32 {
            let block = ((data_start + data_area.len()) / 512) as u32;
            data_area.extend_from_slice(bytes);
            data_area.resize(data_area.len().div_ceil(512) * 512, 0);
            block
        };
        match item {
            Item::Dir { first, count, .. } => {
                e[0..4].copy_from_slice(&name_off.to_le_bytes());
                e[4..8].copy_from_slice(&0x7FFF_FF00u32.to_le_bytes());
                e[8..12].copy_from_slice(&first.to_le_bytes());
                e[12..16].copy_from_slice(&count.to_le_bytes());
            }
            Item::File { data, compress, flag, .. } => {
                let stored = if *compress { deflate(data) } else { data.clone() };
                let block = place(&stored);
                let stored_size = if *compress { stored.len() as u32 } else { 0 };
                e[0..2].copy_from_slice(&(name_off as u16).to_le_bytes());
                e[2..5].copy_from_slice(&stored_size.to_le_bytes()[..3]);
                e[5..8].copy_from_slice(&block.to_le_bytes()[..3]);
                e[8..12].copy_from_slice(&(data.len() as u32).to_le_bytes());
                e[12..16].copy_from_slice(&flag.to_le_bytes());
            }
            Item::Resource { stored, flags, size_field, .. } => {
                let block = place(stored) | 0x80_0000;
                e[0..2].copy_from_slice(&(name_off as u16).to_le_bytes());
                e[2..5].copy_from_slice(&size_field.unwrap_or(stored.len() as u32).to_le_bytes()[..3]);
                e[5..8].copy_from_slice(&block.to_le_bytes()[..3]);
                e[8..12].copy_from_slice(&flags.0.to_le_bytes());
                e[12..16].copy_from_slice(&flags.1.to_le_bytes());
            }
        }
        entries.extend_from_slice(&e);
    }
    let mut out = Vec::new();
    for w in [0x5250_4637u32, items.len() as u32, names.len() as u32, 0x4E45_504F] {
        out.extend_from_slice(&w.to_le_bytes());
    }
    out.extend_from_slice(&entries);
    out.extend_from_slice(&names);
    out.resize(data_start, 0);
    out.extend_from_slice(&data_area);
    out
}

/// A root directory with `files` as its children.
pub fn flat(files: Vec<Item>) -> Vec<u8> {
    let mut items = vec![Item::Dir { name: "", first: 1, count: files.len() as u32 }];
    items.extend(files);
    build(&items)
}

pub fn set_word(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// Entry `i` starts at this offset.
pub fn entry_at(i: usize) -> usize {
    16 + i * 16
}

/// Encrypts the table of an archive built by [`build`] with AES and sets the marker.
pub fn encrypt_toc_aes(bytes: &mut [u8], key: &[u8; 32]) {
    let count = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let names = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    encrypt_aes(&mut bytes[16..16 + count * 16], key);
    encrypt_aes(&mut bytes[16 + count * 16..16 + count * 16 + names], key);
    set_word(bytes, 12, AES_MARKER);
}

/// A key set of made-up bytes. With all tables zero, NG decryption turns every
/// 16-byte block into `last_round` (little-endian words), whatever it was.
pub fn fake_keys(aes_key: [u8; 32], last_round: [u32; 4]) -> Arc<GtaVKeys> {
    let mut ng_keys = vec![0u8; 101 * 272];
    for key in ng_keys.chunks_mut(272) {
        for (i, w) in last_round.iter().enumerate() {
            key[(64 + i) * 4..(65 + i) * 4].copy_from_slice(&w.to_le_bytes());
        }
    }
    let lut: [u8; 256] = std::array::from_fn(|i| i as u8);
    Arc::new(GtaVKeys::from_parts(aes_key, lut, &ng_keys, &vec![0u8; 17 * 16 * 256 * 4]).unwrap())
}
