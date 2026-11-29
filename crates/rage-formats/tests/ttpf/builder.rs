use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A folder of its own below `CARGO_TARGET_TMPDIR`, removed again when dropped.
pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new() -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rage-formats-ttpf-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    pub fn write(&self, name: &str, data: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, data).unwrap();
        path
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One chunk of the pool's virtual space as it lies in the file.
#[derive(Clone)]
pub struct Chunk {
    pub codec: u8,
    /// Where it starts in the virtual space, in pages of 4 KiB.
    pub page: u64,
    /// Its bytes in the file (the packed ones for a packed codec).
    pub bytes: Vec<u8>,
}

/// What the pool says about a texture (the fields of a 16-byte record).
#[derive(Clone, Copy)]
pub struct Record {
    pub width: u32,
    pub height: u32,
    pub mips: u32,
    pub format: u32,
    pub depth: u32,
    pub dimension: u32,
    pub mode: u32,
    pub page: u32,
}

impl Record {
    /// A plain 2D texture with 4 KiB tiles.
    pub fn plain(width: u32, height: u32, mips: u32, format: u32, page: u32) -> Self {
        Self { width, height, mips, format, depth: 1, dimension: 1, mode: 2, page }
    }

    fn bytes(&self) -> [u8; 16] {
        let a = (self.width - 1) | (self.height - 1) << 14 | self.mips << 28;
        let b = self.format << 3 | (self.depth - 1) << 10 | self.dimension << 21 | self.mode << 23;
        let mut out = [0u8; 16];
        out[..4].copy_from_slice(&a.to_le_bytes());
        out[4..8].copy_from_slice(&b.to_le_bytes());
        out[8..12].copy_from_slice(&self.page.to_le_bytes());
        out
    }
}

pub struct Pool {
    pub chunks: Vec<Chunk>,
    /// End of the virtual space, in pages.
    pub end_page: u64,
    pub records: Vec<Record>,
    pub keys: Vec<u64>,
}

impl Pool {
    /// A pool with one stored chunk from page 1 on, holding `pages` pages, and these textures.
    pub fn stored(pages: usize, bytes: Vec<u8>, records: Vec<Record>) -> Self {
        let keys = (0..records.len() as u64).map(|i| 0x100 + i).collect();
        Pool { chunks: vec![Chunk { codec: 0, page: 1, bytes }], end_page: 1 + pages as u64, records, keys }
    }

    /// The pool as a file.
    pub fn build(&self) -> Vec<u8> {
        let words = self.chunks.len() + 1;
        let table_end = 24 + words * 8;
        let etpf = table_end.next_multiple_of(256);
        let list_len = 16 + self.records.len() * 16 + self.keys.len() * 8;
        let mut offset = (etpf + list_len).next_multiple_of(256);
        let mut table = Vec::new();
        let mut body = Vec::new();
        for c in &self.chunks {
            let range = c.bytes.len().next_multiple_of(256);
            let padding = (range - c.bytes.len()) as u64;
            let word = (offset as u64 / 256) | u64::from(c.codec) << 26 | c.page << 30 | padding << 52;
            table.extend_from_slice(&word.to_le_bytes());
            body.extend_from_slice(&c.bytes);
            body.resize(body.len().next_multiple_of(256), 0);
            offset += range;
        }
        table.extend_from_slice(&((offset as u64 / 256) | self.end_page << 30).to_le_bytes());
        let mut file = b"RDS5".to_vec();
        file.extend_from_slice(&((words + 1) as u32).to_le_bytes());
        file.extend_from_slice(&((self.end_page * 4096) | (22 << 56)).to_le_bytes());
        file.extend_from_slice(&[0; 8]);
        file.extend_from_slice(&table);
        file.resize(etpf, 0);
        file.extend_from_slice(b"ETPF");
        file.extend_from_slice(&634u32.to_le_bytes());
        file.extend_from_slice(&(self.records.len() as u32).to_le_bytes());
        file.extend_from_slice(&((self.records.len() * 16) as u32).to_le_bytes());
        for r in &self.records {
            file.extend_from_slice(&r.bytes());
        }
        for k in &self.keys {
            file.extend_from_slice(&k.to_le_bytes());
        }
        file.resize((etpf + list_len).next_multiple_of(256), 0);
        file.extend_from_slice(&body);
        file
    }
}

/// The address inside a 4 KiB tile of element (x, y) with 4-byte elements.
pub fn tile_offset(x: usize, y: usize) -> usize {
    const PATTERN: [i8; 12] = [0, 0, 1, 2, -1, -2, -3, 3, -4, 4, -5, 5];
    PATTERN.iter().enumerate().fold(0, |acc, (bit, &s)| {
        let source = match s {
            s if s > 0 => x >> (s - 1),
            s if s < 0 => y >> (-s - 1),
            _ => 0,
        };
        acc | (source & 1) << bit
    })
}
