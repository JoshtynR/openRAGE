use rage_resource::Resource;

use super::super::*;

pub(super) const S: u32 = 0x5000_0000;
pub(super) const G: u32 = 0x6000_0000;

pub(super) fn put(m: &mut [u8], at: usize, v: u32) {
    m[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

pub(super) fn put16(m: &mut [u8], at: usize, v: u16) {
    m[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

pub(super) fn putf(m: &mut [u8], at: usize, v: f32) {
    put(m, at, v.to_bits());
}

pub(super) fn text(m: &mut [u8], at: usize, s: &str) {
    m[at..at + s.len()].copy_from_slice(s.as_bytes());
    m[at + s.len()] = 0;
}

/// A drawable with one triangle (position and uv, stride 20), one shader with one texture parameter named
/// `pack:/Brick.DDS`, and room for skeleton, bone table, dictionary and fragment parts.
pub(super) fn base() -> (Vec<u8>, Vec<u8>) {
    let mut m = vec![0u8; 0x2000];
    put(&mut m, 0x08, S + 0x100);
    put(&mut m, 0x40, S + 0x200);
    put(&mut m, 0x100 + 0x08, S + 0x120);
    put16(&mut m, 0x100 + 0x0C, 1);
    put(&mut m, 0x120, S + 0x140);
    let sh = 0x140;
    put(&mut m, sh + 0x14, S + 0x1A0);
    put(&mut m, sh + 0x1C, 1);
    put(&mut m, sh + 0x24, S + 0x1A8);
    put(&mut m, sh + 0x28, 0x1234);
    put(&mut m, sh + 0x34, S + 0x1B0);
    put(&mut m, sh + 0x44, S + 0x310);
    put(&mut m, 0x1A0, S + 0x1C0);
    put(&mut m, 0x1B0, 0xAABB);
    put(&mut m, 0x1C0 + 0x14, S + 0x1E0);
    text(&mut m, 0x310, "gta_default");
    text(&mut m, 0x1E0, "pack:/Brick.DDS");
    put(&mut m, 0x200, S + 0x210);
    put16(&mut m, 0x204, 1);
    put(&mut m, 0x210, S + 0x220);
    let model = 0x220;
    put(&mut m, model + 0x04, S + 0x250);
    put16(&mut m, model + 0x08, 1);
    put(&mut m, model + 0x10, S + 0x258);
    put(&mut m, 0x250, S + 0x260);
    let g = 0x260;
    put(&mut m, g + 0x0C, S + 0x2B0);
    put(&mut m, g + 0x1C, S + 0x2D0);
    let vb = 0x2B0;
    put16(&mut m, vb + 0x04, 3);
    put(&mut m, vb + 0x08, G);
    put(&mut m, vb + 0x0C, 20);
    put(&mut m, vb + 0x10, S + 0x2F0);
    put(&mut m, 0x2F0, 1 | 1 << 6);
    put(&mut m, 0x2F0 + 8, 6 | 5 << 24);
    let ib = 0x2D0;
    put(&mut m, ib + 0x04, 3);
    put(&mut m, ib + 0x08, G + 60);
    let mut gfx = vec![0u8; 0x100];
    for (i, p) in [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]].iter().enumerate() {
        for (k, v) in p.iter().enumerate() {
            putf(&mut gfx, i * 20 + k * 4, *v);
        }
        putf(&mut gfx, i * 20 + 12, i as f32);
    }
    for i in 0..3 {
        put16(&mut gfx, 60 + i * 2, i as u16);
    }
    (m, gfx)
}

pub(super) fn resource(m: Vec<u8>, gfx: Vec<u8>) -> Resource {
    Resource { version: TYPE_DRAWABLE, system: m, graphics: gfx }
}

pub(super) fn parse_after(edit: impl Fn(&mut Vec<u8>, &mut Vec<u8>)) -> Result<Drawable, ResourceError> {
    let (mut m, mut g) = base();
    edit(&mut m, &mut g);
    parse_wdr(&resource(m, g))
}

pub(super) fn error_after(edit: impl Fn(&mut Vec<u8>, &mut Vec<u8>)) -> String {
    match parse_after(edit) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("expected an error"),
    }
}

pub(super) const VB: usize = 0x2B0;
pub(super) const IB: usize = 0x2D0;
pub(super) const DECL: usize = 0x2F0;
pub(super) const GEOMETRY: usize = 0x260;
pub(super) const MODEL: usize = 0x220;
