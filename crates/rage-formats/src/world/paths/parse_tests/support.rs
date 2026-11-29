use super::super::*;

pub(super) const BASE: u64 = 0x5000_0000;

pub(super) struct Mem(pub(super) Vec<u8>);

impl Mem {
    pub(super) fn new(len: usize) -> Self {
        Self(vec![0; len])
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
    pub(super) fn ptr(&mut self, at: usize, target: usize) {
        self.put(at, &(BASE + target as u64).to_le_bytes());
    }
    pub(super) fn vec3(&mut self, at: usize, v: [f32; 3]) {
        for (k, c) in v.iter().enumerate() {
            self.put(at + k * 4, &c.to_le_bytes());
        }
    }
    pub(super) fn res(self) -> Resource {
        Resource { version: 1, system: self.0, graphics: Vec::new() }
    }
}

pub(super) fn labels(d: &Drawable) -> Vec<String> {
    d.shaders.iter().map(|s| shaders::label(s.name_hash)).collect()
}

pub(super) fn indices_of(d: &Drawable, material: u8) -> usize {
    let hash = MATERIAL_BASE + material as u32;
    let at = d.shaders.iter().position(|s| s.name_hash == hash).unwrap();
    d.meshes.iter().find(|m| m.shader as usize == at).unwrap().indices.len()
}

#[derive(Default, Clone, Copy)]
pub(super) struct Node {
    pub(super) area: u16,
    pub(super) first: u16,
    pub(super) links: u8,
    pub(super) raw: [i16; 3],
}

pub(super) const NODES_AT: usize = 0x40;

pub(super) fn ynd(nodes: &[Node], vehicle: u32, links: &[(u16, u16)]) -> Resource {
    let links_at = NODES_AT + nodes.len() * 40;
    let mut m = Mem::new(links_at + links.len() * 8 + 8);
    m.ptr(0x10, NODES_AT);
    m.u32(0x18, nodes.len() as u32);
    m.u32(0x1C, vehicle);
    m.ptr(0x28, links_at);
    m.u32(0x30, links.len() as u32);
    for (i, n) in nodes.iter().enumerate() {
        let at = NODES_AT + i * 40;
        m.u16(at + 0x10, n.area);
        m.u16(at + 0x1A, n.first);
        m.put(at + 0x1C, &n.raw[0].to_le_bytes());
        m.put(at + 0x1E, &n.raw[1].to_le_bytes());
        m.put(at + 0x22, &n.raw[2].to_le_bytes());
        m.0[at + 0x25] = n.links << 3;
    }
    for (i, (area, node)) in links.iter().enumerate() {
        m.u16(links_at + i * 8, *area);
        m.u16(links_at + i * 8 + 2, *node);
    }
    m.res()
}

pub(super) fn recording(times_and_points: &[(u32, [f32; 3])]) -> Resource {
    let mut m = Mem::new(0x40 + times_and_points.len() * 32);
    m.ptr(0x10, 0x40);
    m.u16(0x18, times_and_points.len() as u16);
    for (i, (t, p)) in times_and_points.iter().enumerate() {
        m.u32(0x40 + i * 32, *t);
        m.vec3(0x40 + i * 32 + 0x14, *p);
    }
    m.res()
}

pub(super) fn waypoints(points: &[[f32; 3]]) -> Resource {
    let mut m = Mem::new(0x40 + points.len() * 20);
    m.ptr(0x18, 0x40);
    m.u32(0x20, points.len() as u32);
    for (i, p) in points.iter().enumerate() {
        m.vec3(0x40 + i * 20, *p);
    }
    m.res()
}

pub(super) fn polygon(flags0: u16, count: u16, first: u16, flags1: u32) -> [u8; 48] {
    let mut p = [0u8; 48];
    p[0..2].copy_from_slice(&flags0.to_le_bytes());
    p[2..4].copy_from_slice(&(count << 5).to_le_bytes());
    p[4..6].copy_from_slice(&first.to_le_bytes());
    p[0x24..0x28].copy_from_slice(&flags1.to_le_bytes());
    p
}

pub(super) fn paged(m: &mut Mem, list: usize, parts: &[(usize, u32)], parts_at: usize) {
    m.ptr(list + 0x10, parts_at);
    m.u32(list + 0x20, parts.len() as u32);
    for (i, (ptr, count)) in parts.iter().enumerate() {
        m.ptr(parts_at + i * 16, *ptr);
        m.u32(parts_at + i * 16 + 8, *count);
    }
}

pub(super) fn quantised(q: [u16; 3]) -> [u8; 6] {
    let mut b = [0u8; 6];
    for (k, v) in q.iter().enumerate() {
        b[k * 2..k * 2 + 2].copy_from_slice(&v.to_le_bytes());
    }
    b
}

/// Offsets inside the test nav mesh.
pub(super) const VERTS_LIST: usize = 0x200;
pub(super) const INDEX_LIST: usize = 0x240;
pub(super) const POLY_LIST: usize = 0x280;
pub(super) const PART_TABLES: usize = 0x300;
pub(super) const DATA: usize = 0x400;

pub(super) fn nav_base() -> Mem {
    let mut m = Mem::new(0x1000);
    m.vec3(0x60, [10.0, 10.0, 2.0]);
    m
}

pub(super) fn put_vertices(m: &mut Mem, at: usize) -> usize {
    let corners = [[0, 0, 0], [65535, 0, 0], [65535, 65535, 0], [0, 65535, 0]];
    for (i, c) in corners.iter().enumerate() {
        m.put(at + i * 6, &quantised(*c));
    }
    corners.len() * 6
}

pub(super) fn nv6(polys: &[u32], indices: &[u16]) -> Vec<u8> {
    let mut m = Mem::new(0x1000);
    m.vec3(0x60, [4.0, 4.0, 1.0]);
    m.vec3(0x800, [-2.0, 0.0, 3.0]);
    m.ptr(0xA0, 0x800);
    m.ptr(0x70, VERTS_LIST);
    paged(&mut m, VERTS_LIST, &[(DATA, 4)], PART_TABLES);
    put_vertices(&mut m, DATA);
    m.ptr(0x80, INDEX_LIST);
    paged(&mut m, INDEX_LIST, &[(DATA + 0x40, indices.len() as u32)], PART_TABLES + 0x20);
    for (i, v) in indices.iter().enumerate() {
        m.u16(DATA + 0x40 + i * 2, *v);
    }
    m.ptr(0x98, POLY_LIST);
    paged(&mut m, POLY_LIST, &[(DATA + 0x100, polys.len() as u32)], PART_TABLES + 0x40);
    for (i, word) in polys.iter().enumerate() {
        m.u32(DATA + 0x100 + i * 44 + 4, *word);
    }
    m.0
}
