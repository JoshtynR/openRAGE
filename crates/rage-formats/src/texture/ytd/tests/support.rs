use rage_resource::Resource;

use crate::texture::ytd::Layout;

/// Writable system and graphics memory with helpers for little-endian fields.
#[derive(Default)]
pub(super) struct Mem {
    pub sys: Vec<u8>,
    pub gfx: Vec<u8>,
}

pub(super) const SYS: u64 = 0x5000_0000;
pub(super) const GFX: u64 = 0x6000_0000;

impl Mem {
    pub fn new(sys_len: usize) -> Self {
        Self { sys: vec![0; sys_len], gfx: Vec::new() }
    }

    pub fn put(&mut self, at: usize, bytes: &[u8]) {
        self.sys[at..at + bytes.len()].copy_from_slice(bytes);
    }

    pub fn u16(&mut self, at: usize, v: u16) {
        self.put(at, &v.to_le_bytes());
    }

    pub fn u32(&mut self, at: usize, v: u32) {
        self.put(at, &v.to_le_bytes());
    }

    pub fn u64(&mut self, at: usize, v: u64) {
        self.put(at, &v.to_le_bytes());
    }

    pub fn text(&mut self, at: usize, s: &str) {
        self.put(at, s.as_bytes());
    }

    /// Appends to graphics memory and returns its address.
    pub fn push_gfx(&mut self, data: &[u8]) -> u64 {
        let at = self.gfx.len() as u64;
        self.gfx.extend_from_slice(data);
        GFX + at
    }

    pub fn resource(self, version: u32) -> Resource {
        Resource { version, system: self.sys, graphics: self.gfx }
    }
}

/// One texture of a synthetic GTA V dictionary.
#[derive(Clone)]
pub(super) struct Spec {
    pub name: &'static str,
    pub width: u16,
    pub height: u16,
    pub depth: u16,
    pub levels: u8,
    /// D3D9 code (Legacy) or DXGI code (Enhanced).
    pub format: u32,
    pub usage: u32,
    pub dimension: u8,
    pub data: Vec<u8>,
}

impl Default for Spec {
    fn default() -> Self {
        Self {
            name: "tex",
            width: 4,
            height: 4,
            depth: 1,
            levels: 1,
            format: 0x3154_5844,
            usage: 20,
            dimension: 0,
            data: (1..=8).collect(),
        }
    }
}

const LIST: usize = 0x40;
const TEXTURES: usize = 0x100;
const NAMES: usize = 0x1000;

/// A GTA V dictionary (Legacy or Enhanced layout) holding `specs`.
pub(super) fn dictionary(layout: Layout, version: u32, specs: &[Spec]) -> Resource {
    let mut m = Mem::new(0x2000);
    m.u64(0x30, SYS + LIST as u64);
    m.u16(0x38, specs.len() as u16);
    for (i, s) in specs.iter().enumerate() {
        let t = TEXTURES + i * 0x100;
        m.u64(LIST + i * 8, SYS + t as u64);
        m.u64(t + 0x28, SYS + (NAMES + i * 0x40) as u64);
        m.text(NAMES + i * 0x40, s.name);
        m.u32(t + 0x40, s.usage);
        let data = m.push_gfx(&s.data);
        match layout {
            Layout::Legacy => {
                m.u16(t + 0x50, s.width);
                m.u16(t + 0x52, s.height);
                m.u16(t + 0x54, s.depth);
                m.u32(t + 0x58, s.format);
                m.sys[t + 0x5D] = s.levels;
                m.u64(t + 0x70, data);
            }
            _ => {
                m.u16(t + 0x18, s.width);
                m.u16(t + 0x1A, s.height);
                m.u16(t + 0x1C, s.depth);
                m.sys[t + 0x1E] = s.dimension;
                m.sys[t + 0x1F] = s.format as u8;
                m.sys[t + 0x22] = s.levels;
                m.u64(t + 0x38, data);
            }
        }
    }
    m.resource(version)
}
