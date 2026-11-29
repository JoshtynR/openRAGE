use super::super::*;

pub(super) const BASE: u64 = 0x5000_0000;

/// A system segment to write little-endian fields into.
pub(super) struct Img(pub Vec<u8>);

impl Img {
    pub(super) fn new(len: usize) -> Self {
        Img(vec![0; len])
    }
    pub(super) fn put(&mut self, at: usize, bytes: &[u8]) {
        self.0[at..at + bytes.len()].copy_from_slice(bytes);
    }
    pub(super) fn u16(&mut self, at: usize, v: u16) {
        self.put(at, &v.to_le_bytes());
    }
    pub(super) fn u32(&mut self, at: usize, v: u32) {
        self.put(at, &v.to_le_bytes());
    }
    pub(super) fn f32(&mut self, at: usize, v: f32) {
        self.put(at, &v.to_le_bytes());
    }
    pub(super) fn ptr(&mut self, at: usize, to: usize) {
        self.put(at, &(BASE + to as u64).to_le_bytes());
    }
    pub(super) fn res(self, version: u32) -> Resource {
        Resource { version, system: self.0, graphics: Vec::new() }
    }
}

pub(super) fn floats(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

pub(super) fn words(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// One channel of a block: its kind, anim sequence, slot and parameters.
pub(super) struct Ch {
    pub kind: usize,
    pub seq: usize,
    pub slot: usize,
    pub params: Vec<u8>,
}

pub(super) fn ch(kind: usize, seq: usize, slot: usize, params: Vec<u8>) -> Ch {
    Ch { kind, seq, slot, params }
}

/// A float channel with one 8-bit field per frame.
pub(super) fn quantised(seq: usize, slot: usize, quantum: f32) -> Ch {
    let mut p = words(&[8]);
    p.extend(floats(&[quantum, 0.0]));
    ch(4, seq, slot, p)
}

pub(super) struct BlockSpec {
    pub kinds: usize,
    pub frames: usize,
    pub frame_len: usize,
    pub frame_data: Vec<u8>,
    pub channels: Vec<Ch>,
}

impl BlockSpec {
    pub(super) fn new(kinds: usize, channels: Vec<Ch>) -> Self {
        BlockSpec { kinds, frames: 0, frame_len: 0, frame_data: Vec::new(), channels }
    }
    pub(super) fn frames(mut self, frames: usize, frame_len: usize, data: &[u8]) -> Self {
        (self.frames, self.frame_len, self.frame_data) = (frames, frame_len, data.to_vec());
        self
    }

    /// The packed data of the block and where its frames start.
    pub(super) fn data(&self) -> (Vec<u8>, usize) {
        let mut order: Vec<&Ch> = self.channels.iter().collect();
        order.sort_by_key(|c| c.kind);
        let mut data: Vec<u8> = order.iter().flat_map(|c| c.params.clone()).collect();
        let frame_offset = data.len();
        let mut frame = self.frame_data.clone();
        frame.resize(self.frame_len * self.frames, 0);
        data.extend(frame);
        for kind in 0..self.kinds {
            let n = order.iter().filter(|c| c.kind == kind).count();
            data.extend((n as u16).to_le_bytes());
        }
        for kind in 0..self.kinds {
            let items: Vec<&&Ch> = order.iter().filter(|c| c.kind == kind).collect();
            for c in &items {
                data.extend(((c.seq << 2 | c.slot) as u16).to_le_bytes());
            }
            if !items.len().is_multiple_of(4) {
                data.extend(vec![0; (4 - items.len() % 4) * 2]);
            }
        }
        (data, frame_offset)
    }

    /// Writes header and data at `at` (data from `at + 0x20`).
    pub(super) fn put(&self, img: &mut Img, at: usize) {
        let (data, frame_offset) = self.data();
        img.u32(at + 0x04, data.len() as u32);
        img.u32(at + 0x0C, frame_offset as u32);
        img.u16(at + 0x16, self.frames as u16);
        img.u16(at + 0x18, self.frame_len as u16);
        img.0[at + 0x1E] = self.kinds as u8;
        img.put(at + 0x20, &data);
    }
}

/// A resource holding one block at `0x20`, and the pointer to it.
pub(super) fn with_block(spec: &BlockSpec) -> (Resource, u64) {
    let mut img = Img::new(0x1000);
    spec.put(&mut img, 0x20);
    (img.res(1), BASE + 0x20)
}

pub(super) fn approx(a: [f32; 4], b: [f32; 4]) {
    assert!(a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-5), "{a:?} != {b:?}");
}
