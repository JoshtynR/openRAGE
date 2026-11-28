use super::*;

pub(super) const SYS: u64 = 0x5000_0000;

/// Flat system memory with a bump allocator; the root structure lives at its start.
pub(super) struct Mem(pub(super) Vec<u8>);

impl Mem {
    pub(super) fn new() -> Self {
        Mem(vec![0; 0x200])
    }

    pub(super) fn alloc(&mut self, len: usize) -> u64 {
        let at = SYS + self.0.len() as u64;
        self.0.resize(self.0.len() + len.max(1).next_multiple_of(16), 0);
        at
    }

    pub(super) fn bytes(&mut self, b: &[u8]) -> u64 {
        let at = self.alloc(b.len());
        self.put(at, b);
        at
    }

    pub(super) fn string(&mut self, s: &str) -> u64 {
        self.bytes(&[s.as_bytes(), &[0]].concat())
    }

    pub(super) fn put(&mut self, at: u64, b: &[u8]) {
        let o = (at - SYS) as usize;
        self.0[o..o + b.len()].copy_from_slice(b);
    }

    pub(super) fn u8(&mut self, at: u64, v: u8) {
        self.put(at, &[v]);
    }

    pub(super) fn u16(&mut self, at: u64, v: u16) {
        self.put(at, &v.to_le_bytes());
    }

    pub(super) fn u32(&mut self, at: u64, v: u32) {
        self.put(at, &v.to_le_bytes());
    }

    pub(super) fn ptr(&mut self, at: u64, v: u64) {
        self.put(at, &v.to_le_bytes());
    }

    pub(super) fn f32s(&mut self, at: u64, v: &[f32]) {
        for (k, x) in v.iter().enumerate() {
            self.put(at + k as u64 * 4, &x.to_le_bytes());
        }
    }

    pub(super) fn res(self, version: u32) -> Resource {
        Resource { version, system: self.0, graphics: Vec::new() }
    }
}

/// A Direct3D-style vertex declaration of Enhanced: `(slot, offset, type)` for each attribute.
pub(super) fn gen9_decl(m: &mut Mem, slots: &[(usize, u32, u8)]) -> u64 {
    let decl = m.alloc(52 * 4 + 52 + 52 + 12);
    for &(slot, offset, t) in slots {
        m.u32(decl + slot as u64 * 4, offset);
        m.u8(decl + 52 * 4 + 52 + slot as u64, t);
    }
    decl
}

pub(super) fn legacy_decl(m: &mut Mem, flags: u32, types: u64) -> u64 {
    let decl = m.alloc(16);
    m.u32(decl, flags);
    m.ptr(decl + 8, types);
    decl
}

pub(super) const ENHANCED_SLOTS: [(usize, u32, u8); 5] =
    [(0, 0, 6), (4, 12, 24), (24, 16, 28), (28, 20, 34), (29, 24, 16)];

/// Three vertices of 32 bytes: position, packed normal, colour, half uv, float uv1.
pub(super) fn enhanced_vertices() -> Vec<u8> {
    let mut out = Vec::new();
    for i in 0..3u32 {
        for x in [i as f32, i as f32 + 1.0, i as f32 + 2.0] {
            out.extend(x.to_le_bytes());
        }
        out.extend(511u32.to_le_bytes());
        out.extend([255, 0, 0, 255]);
        out.extend([0x00, 0x3C, 0x00, 0x40]);
        out.extend(0.5f32.to_le_bytes());
        out.extend(0.25f32.to_le_bytes());
    }
    out
}

/// What `sga_geometry` builds: a vertex buffer and an index buffer; the defaults are Enhanced with 3 vertices of 32 bytes.
pub(super) struct Sga<'a> {
    pub(super) layout_gen: Gen,
    pub(super) count: u32,
    pub(super) stride: u16,
    pub(super) vdata: &'a [u8],
    pub(super) decl: u64,
    pub(super) indices: &'a [u32],
    pub(super) index_size: u16,
}

impl Default for Sga<'_> {
    fn default() -> Self {
        Self { layout_gen: Gen::Enhanced, count: 3, stride: 32, vdata: &[], decl: 0, indices: &[], index_size: 2 }
    }
}

pub(super) fn sga_geometry(m: &mut Mem, spec: &Sga) -> u64 {
    let Sga { layout_gen, count, stride, vdata, decl, indices, index_size } = *spec;
    let vb = m.alloc(0x40);
    m.u32(vb + 8, count);
    m.u16(vb + 0x0C, stride);
    let data = m.bytes(vdata);
    m.ptr(vb + 0x18, data);
    m.ptr(vb + 0x38, decl);
    let ib = m.alloc(0x20);
    m.u32(ib + 8, indices.len() as u32);
    m.u16(ib + 0x0C, index_size);
    let idata: Vec<u8> = if index_size == 4 {
        indices.iter().flat_map(|i| i.to_le_bytes()).collect()
    } else {
        indices.iter().flat_map(|i| (*i as u16).to_le_bytes()).collect()
    };
    let idata = m.bytes(&idata);
    m.ptr(ib + 0x18, idata);
    let g = m.alloc(0x80);
    if layout_gen == Gen::Rdr2 {
        m.ptr(g + 0x08, vb);
        m.ptr(g + 0x10, ib);
    } else {
        m.ptr(g + 0x18, vb);
        m.ptr(g + 0x38, ib);
    }
    g
}

pub(super) fn enhanced_geometry(m: &mut Mem, indices: &[u32]) -> u64 {
    let decl = gen9_decl(m, &ENHANCED_SLOTS);
    sga_geometry(m, &Sga { vdata: &enhanced_vertices(), decl, indices, ..Sga::default() })
}

/// A model with `geoms`, a shader mapping and its skeleton binding at `binding_at`.
pub(super) fn model(m: &mut Mem, geoms: &[u64], mapping: Option<&[u16]>, binding_at: u64, binding: u32) -> u64 {
    let model = m.alloc(0x40);
    let list = m.alloc(geoms.len() * 8);
    for (i, g) in geoms.iter().enumerate() {
        m.ptr(list + i as u64 * 8, *g);
    }
    m.ptr(model + 0x08, list);
    m.u16(model + 0x10, geoms.len() as u16);
    if let Some(mapping) = mapping {
        let at = m.bytes(&mapping.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
        m.ptr(model + 0x20, at);
    }
    m.u32(model + binding_at, binding);
    model
}

/// A list header (pointer, count) of `models`.
pub(super) fn model_list(m: &mut Mem, models: &[u64]) -> u64 {
    let array = m.alloc(models.len() * 8);
    for (i, md) in models.iter().enumerate() {
        m.ptr(array + i as u64 * 8, *md);
    }
    let header = m.alloc(16);
    m.ptr(header, array);
    m.u16(header + 8, models.len() as u16);
    header
}

/// A drawable structure whose detail level `lod` lists `models`.
pub(super) fn drawable_at(m: &mut Mem, at: Option<u64>, lod: u64, models: &[u64]) -> u64 {
    let d = at.unwrap_or_else(|| m.alloc(0x80));
    let list = model_list(m, models);
    m.ptr(d + 0x50 + lod * 8, list);
    d
}

/// A skeleton structure with bones `(name, tag, parent, translation)` in the GTA V or the RDR2 layout.
pub(super) fn skeleton(m: &mut Mem, rdr2: bool, bones: &[(&str, u16, i16, [f32; 3])]) -> u64 {
    let sk = m.alloc(0x80);
    let array = m.alloc(bones.len() * 0x50);
    let (list, name, tag, parent) = if rdr2 { (0x28, 0x30, 0x4A, 0x46) } else { (0x20, 0x38, 0x44, 0x32) };
    for (i, (n, t, p, tr)) in bones.iter().enumerate() {
        let b = array + i as u64 * 0x50;
        m.f32s(b, &[0.0, 0.0, 0.0, 1.0]);
        m.f32s(b + 0x10, tr);
        m.f32s(b + 0x20, &[1.0, 1.0, 1.0]);
        if !n.is_empty() {
            let s = m.string(n);
            m.ptr(b + name, s);
        }
        m.u16(b + tag, *t);
        m.u16(b + parent, *p as u16);
    }
    m.ptr(sk + list, array);
    m.u16(sk + 0x5E, bones.len() as u16);
    sk
}

/// An Enhanced shader: textures with the slots `(hash, slot)` of its parameter block.
pub(super) fn sga_shader(m: &mut Mem, name_hash: u32, textures: &[u64], num: u8, params: &[(u32, u32)]) -> u64 {
    let s = m.alloc(0x30);
    m.u32(s, name_hash);
    let ptrs = m.alloc(textures.len() * 8);
    for (i, t) in textures.iter().enumerate() {
        m.ptr(ptrs + i as u64 * 8, *t);
    }
    m.ptr(s + 0x10, ptrs);
    let infos = m.alloc(8 + params.len() * 8);
    m.u8(infos + 1, num);
    m.u8(infos + 4, params.len() as u8);
    for (k, (hash, slot)) in params.iter().enumerate() {
        m.u32(infos + 8 + k as u64 * 8, *hash);
        m.u32(infos + 12 + k as u64 * 8, *slot);
    }
    m.ptr(s + 0x20, infos);
    s
}

pub(super) fn group(m: &mut Mem, shaders: &[u64]) -> u64 {
    let g = m.alloc(0x40);
    let list = m.alloc(shaders.len() * 8);
    for (i, s) in shaders.iter().enumerate() {
        m.ptr(list + i as u64 * 8, *s);
    }
    m.ptr(g + 0x10, list);
    m.u16(g + 0x18, shaders.len() as u16);
    g
}
