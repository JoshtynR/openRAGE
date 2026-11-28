use super::support::{Mem, SYS, Sga, drawable_at, gen9_decl, group, model, sga_geometry, sga_shader, skeleton};
use super::*;

/// An RDR2 geometry of `count` vertices in streams: positions, then packed normals, then half uvs.
fn rdr2_geometry(m: &mut Mem, indices: &[u32]) -> u64 {
    let count = 2u32;
    let mut data = Vec::new();
    for x in [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0] {
        data.extend(x.to_le_bytes());
    }
    data.extend(0xFFFF_FFFFu32.to_le_bytes());
    data.extend(0u32.to_le_bytes());
    data.extend([0x00, 0x3C, 0x00, 0x40, 0x00, 0x40, 0x00, 0x3C]);
    let decl = gen9_decl(m, &[(0, 0, 6), (4, 24, 24), (28, 32, 34)]);
    sga_geometry(m, &Sga { layout_gen: Gen::Rdr2, count, stride: 20, vdata: &data, decl, indices, ..Sga::default() })
}

fn rdr2_part(m: &mut Mem, indices: &[u32]) -> u64 {
    let g = rdr2_geometry(m, indices);
    let md = model(m, &[g], None, 0x30, 0);
    let d = drawable_at(m, None, 0, &[md]);
    let group = group(m, &[]);
    m.ptr(d + 0x10, group);
    d
}

#[test]
fn rdr2_attributes_are_stored_as_separate_streams() {
    let mut m = Mem::new();
    let d = rdr2_part(&mut m, &[0, 1, 0]);
    let res = m.res(0);
    let d = read_drawable_gen(&res, d, Gen::Rdr2).unwrap();
    let mesh = &d.meshes[0];
    assert_eq!(mesh.positions, [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]);
    assert_eq!(mesh.normals, [[1.0, 1.0, 1.0], [-1.0, -1.0, -1.0]], "normals are unsigned here");
    assert_eq!(mesh.uvs, [[1.0, 2.0], [2.0, 1.0]]);
    assert_eq!(mesh.indices, [0, 1, 0]);
}

#[test]
fn an_rdr2_stream_that_does_not_fit_the_buffer_is_left_out() {
    let mut m = Mem::new();
    let decl = gen9_decl(&mut m, &[(0, 0, 6), (28, 40, 34)]);
    let g = sga_geometry(
        &mut m,
        &Sga {
            layout_gen: Gen::Rdr2,
            count: 2,
            stride: 20,
            vdata: &[0u8; 40],
            decl,
            indices: &[0, 1, 0],
            ..Sga::default()
        },
    );
    let md = model(&mut m, &[g], None, 0x30, 0);
    let d = drawable_at(&mut m, None, 0, &[md]);
    let d = read_drawable_gen(&m.res(0), d, Gen::Rdr2).unwrap();
    assert_eq!(d.meshes[0].positions.len(), 2);
    assert!(d.meshes[0].uvs.is_empty(), "the uv stream lies past the end");
}

fn rdr2_skinned(table: Option<&[u16]>, model_tags: Option<&[u16]>) -> Mesh {
    let mut m = Mem::new();
    let mut data = Vec::new();
    for x in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0] {
        data.extend(x.to_le_bytes());
    }
    data.extend([255, 0, 0, 0, 255, 0, 0, 0]);
    data.extend([0, 1, 2, 3, 2, 2, 2, 2]);
    let decl = gen9_decl(&mut m, &[(0, 0, 6), (16, 24, 28), (20, 32, 30)]);
    let g = sga_geometry(
        &mut m,
        &Sga { layout_gen: Gen::Rdr2, count: 2, stride: 20, vdata: &data, decl, indices: &[0, 1, 0], ..Sga::default() },
    );
    if let Some(ids) = table {
        let at = m.bytes(&ids.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
        m.ptr(g + 0x18, at);
    }
    let md = model(&mut m, &[g], None, 0x30, 0);
    if let Some(tags) = model_tags {
        let at = m.bytes(&tags.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
        m.ptr(md + 0x28, at);
        m.u32(md + 0x30, 0x100 | tags.len() as u32);
    }
    let d = drawable_at(&mut m, None, 0, &[md]);
    let res = m.res(0);
    read_drawable_gen(&res, d, Gen::Rdr2).unwrap().meshes.remove(0)
}

#[test]
fn rdr2_blend_indices_go_through_the_geometry_table() {
    let mesh = rdr2_skinned(Some(&[10, 11, 12, 13]), None);
    assert_eq!(mesh.bone_indices, [[10, 11, 12, 13], [12, 12, 12, 12]]);
    assert_eq!(mesh.bone_weights[0], [1.0, 0.0, 0.0, 0.0]);
    assert!(mesh.bone_tags.is_empty());
}

#[test]
fn rdr2_blend_indices_without_a_table_stay() {
    let mesh = rdr2_skinned(None, None);
    assert_eq!(mesh.bone_indices, [[0, 1, 2, 3], [2, 2, 2, 2]]);
}

#[test]
fn an_rdr2_table_that_is_cut_off_leaves_the_indices() {
    let mut m = Mem::new();
    let g = rdr2_geometry(&mut m, &[0, 1, 0]);
    let mut mesh = Mesh { bone_indices: vec![[0, 1, 2, 3]], ..Default::default() };
    let at = SYS + m.0.len() as u64 - 4;
    m.ptr(g + 0x18, at);
    let res = m.res(0);
    remap_bones_rdr2(&res, g, &mut mesh).unwrap();
    assert_eq!(mesh.bone_indices, [[0, 1, 2, 3]]);
}

#[test]
fn a_skinned_rdr2_model_without_a_table_names_its_bones_by_tag() {
    let mesh = rdr2_skinned(None, Some(&[500, 501]));
    assert_eq!(mesh.bone_tags, [500, 501]);
    let mesh = rdr2_skinned(Some(&[1, 2, 3, 4]), Some(&[500, 501]));
    assert!(mesh.bone_tags.is_empty(), "a geometry with a table of its own uses it");
}

/// A fragment of RDR2: a body with one mesh, a skeleton, cloth and children (`wheel`: its group names the bone).
fn rdr2_fragment() -> Resource {
    let mut m = Mem::new();
    let body = rdr2_part(&mut m, &[0, 1, 0]);
    let shader = sga_shader(&mut m, 0x55, &[], 0, &[]);
    let g = group(&mut m, &[shader]);
    m.ptr(body + 0x10, g);
    let sk = skeleton(&mut m, true, &[("root", 100, -1, [0.0; 3]), ("wheel_lf", 200, 0, [1.0, 0.0, 0.0])]);
    m.ptr(body + 0x18, sk);
    m.ptr(SYS + 0x20, body);
    // Cloth: a list of 16-byte entries, each pointing at a cloth whose drawable is at 0x18.
    let cloth_drawable = rdr2_part(&mut m, &[0, 1, 0]);
    let cloth = m.alloc(0x20);
    m.ptr(cloth + 0x18, cloth_drawable);
    let list = m.alloc(32);
    m.ptr(list, cloth);
    m.ptr(list + 16, cloth);
    m.ptr(SYS + 0x48, list);
    m.u16(SYS + 0x50, 2);
    // Children: three drawables, three groups.
    let kids: Vec<u64> = (0..3).map(|_| rdr2_part(&mut m, &[0, 1, 0])).collect();
    let empty = m.alloc(0x80);
    let kids_list = m.alloc(8 * 5);
    for (i, k) in kids.iter().enumerate() {
        m.ptr(kids_list + i as u64 * 8, *k);
    }
    m.ptr(kids_list + 24, empty);
    m.ptr(kids_list + 32, kids[0]);
    let groups = m.alloc(24);
    for (i, (name, parent)) in [("wheel_lf", 0xFFu8), ("unnamed", 0), ("none", 0xFF)].iter().enumerate() {
        let gr = m.alloc(0x60);
        m.u8(gr + 6, *parent);
        m.put(gr + 0x4F, name.as_bytes());
        m.ptr(groups + i as u64 * 8, gr);
    }
    let group_of = m.bytes(&[0, 0, 1, 0, 2, 0, 0, 0, 0, 0]);
    let lod = m.alloc(0x150);
    m.ptr(lod + 0xC8, groups);
    m.ptr(lod + 0x110, group_of);
    m.ptr(lod + 0x118, kids_list);
    m.u8(lod + 0x140, 3);
    m.u8(lod + 0x146, 5);
    let physics = m.alloc(0x40);
    m.ptr(physics + 0x10, lod);
    m.ptr(SYS + 0x90, physics);
    m.res(0)
}

#[test]
fn an_rdr2_fragment_has_a_body_cloth_and_children() {
    let res = rdr2_fragment();
    let f = parse_fragment_rdr2(&res).unwrap();
    assert_eq!(f.drawable.meshes.len(), 1);
    assert_eq!(f.drawable.shaders.len(), 1);
    assert_eq!(f.drawable.skeleton.as_ref().unwrap().bones.len(), 2);
    assert_eq!(f.cloths.len(), 1, "a cloth listed twice is read once");
    assert_eq!(f.cloths[0].shaders[0].name_hash, 0x55, "a cloth without shaders uses the body's");
    assert_eq!(f.children.len(), 3);
    assert_eq!(f.children.iter().map(|c| c.bone_tag).collect::<Vec<_>>(), [200, 200, 100]);
    assert_eq!(f.children[0].drawable.shaders[0].name_hash, 0x55);
}

#[test]
fn an_rdr2_skeleton_can_be_read_without_the_meshes() {
    let res = rdr2_fragment();
    let s = fragment_skeleton_rdr2(&res).unwrap().unwrap();
    assert_eq!(s.bones.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["root", "wheel_lf"]);
}

#[test]
fn an_rdr2_fragment_without_a_skeleton_has_none() {
    let mut res = rdr2_fragment();
    let body = res.u64(SYS + 0x20).unwrap();
    res.bytes_mut(body + 0x18, 8).unwrap().fill(0);
    assert!(fragment_skeleton_rdr2(&res).unwrap().is_none());
}

#[test]
fn an_rdr2_fragment_without_a_drawable_is_an_error() {
    let m = Mem::new();
    let res = m.res(0);
    assert_eq!(parse_fragment_rdr2(&res).unwrap_err().to_string(), "fragment without a drawable");
    assert!(fragment_skeleton_rdr2(&res).is_err());
}

#[test]
fn an_rdr2_body_is_found_among_the_roots_pointers() {
    let mut res = rdr2_fragment();
    let body = res.u64(SYS + 0x20).unwrap();
    res.bytes_mut(SYS + 0x20, 8).unwrap().fill(0);
    res.bytes_mut(SYS + 0x60, 8).unwrap().copy_from_slice(&body.to_le_bytes());
    assert_eq!(parse_fragment_rdr2(&res).unwrap().drawable.meshes.len(), 1);
}

#[test]
fn an_rdr2_fragment_that_is_all_cloth_keeps_its_bare_body() {
    let mut res = rdr2_fragment();
    let body = res.u64(SYS + 0x20).unwrap();
    res.bytes_mut(body + 0x50, 8).unwrap().fill(0);
    let f = parse_fragment_rdr2(&res).unwrap();
    assert!(f.drawable.meshes.is_empty());
    assert_eq!(f.drawable.skeleton.as_ref().unwrap().bones.len(), 2);
}

#[test]
fn an_rdr2_fragment_without_physics_has_no_children() {
    let mut res = rdr2_fragment();
    res.bytes_mut(SYS + 0x90, 8).unwrap().fill(0);
    assert!(parse_fragment_rdr2(&res).unwrap().children.is_empty());
}

#[test]
fn rdr2_drawable_dictionaries_and_drawables_are_read() {
    let mut m = Mem::new();
    let a = rdr2_part(&mut m, &[0, 1, 0]);
    let list = m.alloc(8);
    m.ptr(list, a);
    m.ptr(SYS + 0x30, list);
    m.u16(SYS + 0x38, 1);
    let res = m.res(0);
    let out = parse_ydd_rdr2(&res).unwrap();
    assert_eq!((out[0].0, out[0].1.meshes.len()), (0, 1));
    let mut m = Mem::new();
    let g = rdr2_geometry(&mut m, &[0, 1, 0]);
    let md = model(&mut m, &[g], None, 0x30, 0);
    drawable_at(&mut m, Some(SYS), 0, &[md]);
    assert_eq!(parse_ydr_rdr2(&m.res(0)).unwrap().meshes.len(), 1);
}
