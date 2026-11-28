use super::support::{Mem, SYS, drawable_at, enhanced_geometry, model};
use super::*;

/// A drawable of one triangle; with `enhanced` the Enhanced layout, else the Legacy one.
fn triangle_drawable(m: &mut Mem) -> u64 {
    let g = enhanced_geometry(m, &[0, 1, 2]);
    let md = model(m, &[g], None, 0x28, 0);
    drawable_at(m, None, 0, &[md])
}

fn fragment_with_child(child_tag: u16, child_mesh: bool, repeated: bool) -> Resource {
    let mut m = Mem::new();
    let body = triangle_drawable(&mut m);
    let name = m.string("pack:/vehicle_x");
    m.ptr(SYS + 0x30, body);
    m.ptr(SYS + 0x58, name);
    let part = if child_mesh { triangle_drawable(&mut m) } else { m.alloc(0x80) };
    let lod = m.alloc(0x130);
    let list = m.alloc(16);
    let mut kids = Vec::new();
    for _ in 0..if repeated { 2 } else { 1 } {
        let c = m.alloc(0xB0);
        m.u16(c + 0x12, child_tag);
        m.ptr(c + 0xA0, part);
        kids.push(c);
    }
    for (i, c) in kids.iter().enumerate() {
        m.ptr(list + i as u64 * 8, *c);
    }
    m.ptr(lod + 0xD0, list);
    m.u8(lod + 0x11E, kids.len() as u8);
    let group = m.alloc(0x40);
    m.ptr(group + 0x18, lod);
    m.ptr(SYS + 0xF0, group);
    m.res(VERSION_YFT_ENHANCED)
}

#[test]
fn a_fragment_has_a_name_and_children_with_meshes() {
    let f = parse_fragment(&fragment_with_child(77, true, false)).unwrap();
    assert_eq!(f.drawable.name, "vehicle_x", "the pack prefix is dropped");
    assert_eq!(f.drawable.meshes.len(), 1);
    assert_eq!(f.children.len(), 1);
    assert_eq!(f.children[0].bone_tag, 77);
    assert_eq!(f.children[0].drawable.meshes.len(), 1);
    assert!(f.cloths.is_empty());
    assert_eq!(parse_yft(&fragment_with_child(77, true, false)).unwrap().name, "vehicle_x");
}

#[test]
fn a_child_listed_twice_is_read_once_and_one_without_meshes_is_left_out() {
    assert_eq!(parse_fragment(&fragment_with_child(1, true, true)).unwrap().children.len(), 1);
    assert!(parse_fragment(&fragment_with_child(1, false, false)).unwrap().children.is_empty());
}

#[test]
fn a_fragment_needs_a_drawable() {
    let m = Mem::new();
    assert_eq!(parse_fragment(&m.res(VERSION_YFT_ENHANCED)).unwrap_err().to_string(), "fragment without drawable");
}

#[test]
fn a_fragment_without_a_physics_group_has_no_children() {
    let mut m = Mem::new();
    let body = triangle_drawable(&mut m);
    m.ptr(SYS + 0x30, body);
    let f = parse_fragment(&m.res(VERSION_YFT_ENHANCED)).unwrap();
    assert!(f.children.is_empty());
    assert_eq!(f.drawable.name, "");
}

#[test]
fn a_drawable_dictionary_pairs_hashes_with_drawables() {
    let mut m = Mem::new();
    let a = triangle_drawable(&mut m);
    let b = triangle_drawable(&mut m);
    let hashes = m.bytes(&[1, 0, 0, 0, 2, 0, 0, 0]);
    let list = m.alloc(16);
    m.ptr(list, a);
    m.ptr(list + 8, b);
    m.ptr(SYS + 0x20, hashes);
    m.ptr(SYS + 0x30, list);
    m.u16(SYS + 0x38, 2);
    let out = parse_ydd(&m.res(VERSION_YDR_ENHANCED)).unwrap();
    assert_eq!(out.iter().map(|(h, d)| (*h, d.meshes.len())).collect::<Vec<_>>(), [(1, 1), (2, 1)]);
}

#[test]
fn a_drawable_dictionary_without_hashes_gives_zero() {
    let mut m = Mem::new();
    let a = triangle_drawable(&mut m);
    let list = m.alloc(8);
    m.ptr(list, a);
    m.ptr(SYS + 0x30, list);
    m.u16(SYS + 0x38, 1);
    assert_eq!(parse_ydd(&m.res(VERSION_YDR_ENHANCED)).unwrap()[0].0, 0);
}
