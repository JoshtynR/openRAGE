use super::super::*;

pub(super) const S: u32 = 0x5000_0000;

pub(super) struct Img(pub(super) Vec<u8>);

impl Img {
    pub(super) fn new() -> Self {
        Img(vec![0; 0x2000])
    }
    pub(super) fn u8(&mut self, at: usize, v: u8) {
        self.0[at] = v;
    }
    pub(super) fn u16(&mut self, at: usize, v: u16) {
        self.0[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
    pub(super) fn u32(&mut self, at: usize, v: u32) {
        self.0[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    pub(super) fn f32(&mut self, at: usize, v: f32) {
        self.u32(at, v.to_bits());
    }
    pub(super) fn ptr(&mut self, at: usize, to: usize) {
        self.u32(at, S + to as u32);
    }
    pub(super) fn res(self) -> Resource {
        Resource { version: 1, system: self.0, graphics: Vec::new() }
    }
    pub(super) fn constant(&mut self, ch: usize, v: f32) {
        self.u8(ch + 5, 4);
        self.f32(ch + 8, v);
    }
    pub(super) fn raw(&mut self, ch: usize, values: &[f32]) {
        self.u8(ch + 5, 1);
        self.ptr(ch + 8, ch + 0x20);
        self.u16(ch + 0x0C, values.len() as u16);
        values.iter().enumerate().for_each(|(i, v)| self.f32(ch + 0x20 + i * 4, *v));
    }
    pub(super) fn quantised(&mut self, ch: usize, bits: u32, count: u32, (scale, offset): (f32, f32), packed: &[u8]) {
        self.u8(ch + 5, 6);
        self.ptr(ch + 8, ch + 0x20);
        self.u32(ch + 0x0C, bits);
        self.u32(ch + 0x10, count);
        self.f32(ch + 0x14, scale);
        self.f32(ch + 0x18, offset);
        self.0[ch + 0x20..ch + 0x20 + packed.len()].copy_from_slice(packed);
    }
    /// A group at `at` holding the channels (at most four pointers).
    pub(super) fn group(&mut self, at: usize, channels: &[usize]) {
        self.u32(at + 0x14, channels.len() as u32);
        for (k, ch) in channels.iter().take(4).enumerate() {
            self.ptr(at + 4 + k * 4, *ch);
        }
    }
    /// A track at `at` with one block per group.
    pub(super) fn track(&mut self, at: usize, (kind, bone, stride): (u8, u16, u32), groups: &[usize]) {
        self.u8(at, kind);
        self.u16(at + 2, bone);
        self.u32(at + 4, stride);
        self.ptr(at + 8, at + 0x20);
        self.u16(at + 0x0C, groups.len() as u16);
        groups.iter().enumerate().for_each(|(i, g)| self.ptr(at + 0x20 + i * 4, *g));
    }
}

/// Packs `bits`-wide values LSB first.
pub(super) fn pack(bits: u32, values: &[u32]) -> Vec<u8> {
    let mut out = vec![0u8; (bits as usize * values.len()).div_ceil(8) + 4];
    for (i, v) in values.iter().enumerate() {
        for b in 0..bits as usize {
            if v >> b & 1 != 0 {
                let at = i * bits as usize + b;
                out[at / 8] |= 1 << (at % 8);
            }
        }
    }
    out
}

pub(super) fn error<T>(r: Result<T, ResourceError>) -> String {
    match r {
        Ok(_) => panic!("expected an error"),
        Err(e) => e.to_string(),
    }
}

pub(super) fn channels_of(m: &mut Img, values: &[[f32; 4]]) -> Vec<usize> {
    (0..4)
        .map(|c| {
            let ch = 0x200 + c * 0x80;
            m.raw(ch, &values.iter().map(|v| v[c]).collect::<Vec<_>>());
            ch
        })
        .collect()
}

pub(super) fn values_of(m: Img, track: usize, frames: usize) -> Option<Track> {
    track_values(&m.res(), 0x5000_0000 + track as u64, frames).unwrap()
}

pub(super) fn blocks_of(m: &mut Img, stride: u32, frames_per_block: &[usize]) -> usize {
    let mut groups = Vec::new();
    for (b, n) in frames_per_block.iter().enumerate() {
        let group = 0x400 + b * 0x40;
        let chans: Vec<usize> = (0..3).map(|c| 0x600 + b * 0x300 + c * 0x80).collect();
        for (c, ch) in chans.iter().enumerate() {
            m.raw(*ch, &(0..*n).map(|f| (b * 100 + c * 10 + f) as f32).collect::<Vec<_>>());
        }
        m.group(group, &chans);
        groups.push(group);
    }
    m.track(0x40, (0, 1, stride), &groups);
    0x40
}

pub(super) fn animation(m: &mut Img, at: usize, frames: u16, name: Option<&[u8]>) {
    m.u16(at + 8, frames);
    m.f32(at + 0x0C, 0.5);
    if let Some(n) = name {
        m.ptr(at + 0x1C, at + 0x100);
        m.0[at + 0x100..at + 0x100 + n.len()].copy_from_slice(n);
    }
}

pub(super) fn dictionary(m: &mut Img, animations: &[usize]) {
    m.ptr(0x18, 0x40);
    m.u16(0x1C, animations.len() as u16);
    for (i, a) in animations.iter().enumerate() {
        if *a != 0 {
            m.ptr(0x40 + i * 4, *a);
        }
    }
}
