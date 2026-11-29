use super::super::{GRAPHICS, SYSTEM};

pub(super) const PAGES: usize = 0x100;
pub(super) const GROUP: usize = 0x120;
pub(super) const LOD: usize = 0x180;
pub(super) const MODELS: usize = 0x1A0;
pub(super) const MODEL: usize = 0x1B0;
pub(super) const GEOMETRIES: usize = 0x200;
pub(super) const GEOMETRY: usize = 0x210;
pub(super) const VB: usize = 0x300;
pub(super) const FORMAT: usize = 0x380;
pub(super) const DESCRIPTOR: usize = 0x500;
pub(super) const IB: usize = 0x520;
pub(super) const NAME: usize = 0x580;
pub(super) const SHADERS: usize = 0x5A0;
pub(super) const SHADER: usize = 0x5B0;
/// Index buffer in the graphics part.
pub(super) const INDEX_DATA: usize = 0x100;

pub(super) fn put(d: &mut [u8], at: usize, bytes: &[u8]) {
    d[at..at + bytes.len()].copy_from_slice(bytes);
}

pub(super) fn pointer(d: &mut [u8], at: usize, base: u64, to: usize) {
    put(d, at, &(base + to as u64).to_le_bytes());
}

pub(super) fn sys_pointer(d: &mut [u8], at: usize, to: usize) {
    pointer(d, at, SYSTEM, to);
}

pub(super) fn f32s(d: &mut [u8], at: usize, values: &[f32]) {
    for (i, v) in values.iter().enumerate() {
        put(d, at + i * 4, &v.to_le_bytes());
    }
}

/// Describes one part of the vertex format: its offset in the buffer, element size and encoding.
pub(super) fn part(s: &mut [u8], slot: usize, offset: u32, size: u8, encoding: u8) {
    put(s, FORMAT + slot * 4, &offset.to_le_bytes());
    s[FORMAT + 0xD0 + slot] = size;
    s[FORMAT + 0x104 + slot] = encoding;
}

/// A drawable with one model of one geometry: a square of two triangles in one cluster, float positions
/// (graphics 0x80) and texture coordinates (0xB0), 4 vertices, 16-bit references; system part 0x900 bytes.
pub(super) fn resource() -> (Vec<u8>, Vec<u8>) {
    let mut s = vec![0u8; 0x900];
    let mut g = vec![0u8; 0x200];
    sys_pointer(&mut s, 8, PAGES);
    s[PAGES + 8] = 1;
    s[PAGES + 9] = 1;
    sys_pointer(&mut s, 16, GROUP);
    f32s(&mut s, 44, &[2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0]);
    sys_pointer(&mut s, 80, LOD);
    sys_pointer(&mut s, 168, NAME);
    put(&mut s, NAME, b"square\0");
    sys_pointer(&mut s, GROUP + 16, SHADERS);
    put(&mut s, GROUP + 24, &[1, 0, 1, 0]);
    sys_pointer(&mut s, SHADERS, SHADER);
    put(&mut s, SHADER, &0xABCD_1234u32.to_le_bytes());
    sys_pointer(&mut s, LOD, MODELS);
    put(&mut s, LOD + 8, &[1, 0, 1, 0]);
    sys_pointer(&mut s, MODELS, MODEL);
    sys_pointer(&mut s, MODEL + 8, GEOMETRIES);
    put(&mut s, MODEL + 16, &[1, 0, 1, 0]);
    sys_pointer(&mut s, GEOMETRIES, GEOMETRY);
    sys_pointer(&mut s, GEOMETRY + 8, VB);
    sys_pointer(&mut s, GEOMETRY + 64, DESCRIPTOR);
    put(&mut s, VB + 8, &0x100u32.to_le_bytes());
    put(&mut s, VB + 12, &[1, 0]);
    pointer(&mut s, VB + 24, GRAPHICS, 0);
    sys_pointer(&mut s, VB + 64, FORMAT);
    part(&mut s, 0, 0x80, 12, 6);
    part(&mut s, 28, 0xB0, 8, 16);
    put(&mut s, FORMAT + 0x138, &(4u32 << 10 | 1).to_le_bytes());
    let corners = [[0.0f32, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    for (i, c) in corners.iter().enumerate() {
        f32s(&mut g, 0x80 + i * 12, &[c[0], c[1]]);
        f32s(&mut g, 0xB0 + i * 8, c);
    }
    sys_pointer(&mut s, DESCRIPTOR, IB);
    put(&mut s, IB + 8, &16u32.to_le_bytes());
    put(&mut s, IB + 12, &[4, 0]);
    pointer(&mut s, IB + 24, GRAPHICS, INDEX_DATA);
    index_buffer(&mut g, &[0x8000_0001, 2, 4, 3 | 1 << 7, 0, 0, 0, 1 << 7 | 2 << 14, 2 << 7 | 3 << 14]);
    for (i, r) in [0u16, 1, 2, 3].iter().enumerate() {
        put(&mut g, INDEX_DATA + 36 + i * 2, &r.to_le_bytes());
    }
    (s, g)
}

/// Writes the words of an index buffer.
pub(super) fn index_buffer(g: &mut [u8], words: &[u32]) {
    for (i, w) in words.iter().enumerate() {
        put(g, INDEX_DATA + i * 4, &w.to_le_bytes());
    }
}

/// Wraps the drawable in a resource of another root: the root's own fields at 0, the drawable (named by
/// its root, so with no name of its own and no page counts) at 0x800.
pub(super) fn inside(mut s: Vec<u8>, drawable_at: usize) -> Vec<u8> {
    let header: Vec<u8> = s[..176].to_vec();
    s[drawable_at..drawable_at + 176].copy_from_slice(&header);
    put(&mut s, drawable_at + 8, &[0; 8]);
    put(&mut s, drawable_at + 168, &[0; 8]);
    s[..176].fill(0);
    sys_pointer(&mut s, 8, PAGES);
    s
}
