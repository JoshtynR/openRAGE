use super::support::{
    bvh_bound, composite_root, composite_with_box, composite_with_bvh, drawable_with, err_text, finish, first_child,
    link_children, quad, read, triangle,
};
use super::*;

fn f32_of(res: &Resource, at: u64) -> f32 {
    f32::from_bits(res.u32(at).unwrap())
}

fn vec3_bytes(v: [f32; 3]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn close(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-4)
}

#[test]
fn the_bound_box_holds_the_mesh_and_a_sphere_around_it() {
    let g = build_geometry(&triangle(), 0).unwrap();
    let mut d = vec![0u8; BVH_BOUND_SIZE];
    put_bound_box(&mut d, 0, &g);
    let f = |at: usize| f32::from_le_bytes(d[at..at + 4].try_into().unwrap());
    assert_eq!([f(0x20), f(0x24), f(0x28)], [2.0, 2.0, 0.0], "box max");
    assert_eq!([f(0x30), f(0x34), f(0x38)], [0.0, 0.0, 0.0], "box min");
    assert_eq!([f(0x40), f(0x44), f(0x48)], [1.0, 1.0, 0.0], "box centre");
    assert_eq!([f(0x50), f(0x54), f(0x58)], [1.0, 1.0, 0.0], "sphere centre");
    assert!((f(0x14) - 2.0f32.sqrt()).abs() < 1e-6, "sphere radius");
}

#[test]
fn a_replaced_composite_holds_the_new_mesh() {
    let template = composite_with_bvh(5);
    let file = replace_collision(&template, false, &quad(), None).unwrap();
    let res = read(&file);
    let (d, stats) = ybn::parse(&res).unwrap();
    assert_eq!((stats.bounds, stats.triangles, stats.vertices), (2, 2, 4));
    assert_eq!(stats.materials, [5], "the template's first material is the default");
    assert_eq!(d.meshes.len(), 1);
    assert_eq!(d.meshes[0].indices.len(), 6);
    assert!(close(d.bounds_min, [0.0, 0.0, 0.0]) && close(d.bounds_max, [2.0, 2.0, 0.0]));
    let corners: Vec<[f32; 3]> = d.meshes[0].indices.iter().map(|&i| d.meshes[0].positions[i as usize]).collect();
    let want = [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 2.0, 0.0], [0.0, 0.0, 0.0], [2.0, 2.0, 0.0], [0.0, 2.0, 0.0]];
    assert!(corners.iter().zip(want).all(|(a, b)| close(*a, b)), "{corners:?}");
    let bound = first_child(&res);
    assert_eq!(res.u8(bound + 0x10).unwrap(), kind::BVH);
    assert_eq!(bvh_bounds(&res, SYS), [bound]);
    check_bvh(&res, bound).unwrap();
}

#[test]
fn the_new_bound_holds_polygons_vertices_and_materials() {
    let template = composite_with_bvh(5);
    let mesh = CollisionMesh { materials: vec![Some(3), None], ..quad() };
    let res = read(&replace_collision(&template, false, &mesh, None).unwrap());
    let bound = first_child(&res);
    assert_eq!(res.u32(bound + 0x84).unwrap(), 4);
    assert_eq!((res.u32(bound + 0xD0).unwrap(), res.u32(bound + 0xD4).unwrap()), (4, 2));
    assert_eq!(res.u8(bound + 0x120).unwrap(), 2);
    let materials = res.u64(bound + 0xF0).unwrap();
    assert_eq!([res.u8(materials).unwrap(), res.u8(materials + 8).unwrap()], [3, 5]);
    let per_polygon = res.u64(bound + 0x118).unwrap();
    assert_eq!(res.bytes(per_polygon, 2).unwrap(), [0, 1]);
    let polys = res.u64(bound + 0x88).unwrap();
    let first = res.bytes(polys, 16).unwrap();
    assert_eq!(first[0] & 7, 0, "a triangle");
    assert_eq!(&first[4..10], [0, 0, 1, 0, 2, 0]);
    assert_eq!(&first[10..16], [0xFF, 0xFF, 0xFF, 0xFF, 1, 0]);
    let area = f32::from_le_bytes(first[0..4].try_into().unwrap());
    assert!((area - 2.0).abs() < 1e-3, "{area}");
    assert_eq!(f32_of(&res, bound + 0x90), 2.0 / 65534.0);
    assert_eq!(f32_of(&res, bound + 0x98), 1e-6);
    assert!(close(
        [f32_of(&res, bound + 0xA0), f32_of(&res, bound + 0xA4), f32_of(&res, bound + 0xA8)],
        [1.0, 1.0, 0.0]
    ));
    let (_, stats) = ybn::parse(&res).unwrap();
    assert_eq!(stats.materials, [3, 5]);
}

#[test]
fn the_composite_keeps_one_child_with_the_boxes_of_the_mesh() {
    let mut b = Builder::new();
    let root = composite_root(&mut b);
    let child = bvh_bound(&mut b, 0);
    link_children(&mut b, root, &[child]);
    let transform = b.add(Segment::System, vec![0xAB; 64]);
    let aabb = b.add(Segment::System, vec![0xCD; 32]);
    let flags = b.add(Segment::System, vec![1, 2, 3, 4, 5, 6, 7, 8]);
    b.pointer(root, 0x78, transform, 0);
    b.pointer(root, 0x88, aabb, 0);
    b.pointer(root, 0x90, flags, 0);
    b.data_mut(root)[0xA8..0xB0].fill(0xEE);
    b.add(Segment::Graphics, vec![7u8; 32]);
    let template = finish(b);
    let res = read(&replace_collision(&template, false, &quad(), None).unwrap());
    assert_eq!(res.graphics[..32], [7u8; 32], "graphics memory is kept");
    assert_eq!(res.u16(SYS + 0xA0).unwrap(), 1);
    assert_eq!(res.u16(SYS + 0xA2).unwrap(), 1);
    assert_eq!(res.u64(SYS + 0xA8).unwrap(), 0, "no hierarchy of its own");
    let transforms = res.u64(SYS + 0x78).unwrap();
    assert_eq!(res.u64(SYS + 0x80).unwrap(), transforms);
    let t = res.bytes(transforms, 64).unwrap();
    for (k, v) in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0].iter().enumerate() {
        let at = (k / 3) * 16 + (k % 3) * 4;
        assert_eq!(t[at..at + 4], v.to_le_bytes(), "element {k}");
    }
    for w in [12, 28, 44, 60] {
        assert_eq!(t[w..w + 4], [0xAB; 4], "the w of a column keeps the template's");
    }
    let aabb = res.bytes(res.u64(SYS + 0x88).unwrap(), 32).unwrap();
    assert_eq!(&aabb[0..12], vec3_bytes([0.0, 0.0, 0.0]));
    assert_eq!(&aabb[16..28], vec3_bytes([2.0, 2.0, 0.0]));
    assert_eq!(&aabb[12..16], [0xCD; 4]);
    let flags = res.u64(SYS + 0x90).unwrap();
    assert_eq!(res.u64(SYS + 0x98).unwrap(), flags);
    assert_eq!(res.bytes(flags, 16).unwrap(), [1, 2, 3, 4, 5, 6, 7, 8, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert!(close([f32_of(&res, SYS + 0x20), f32_of(&res, SYS + 0x24), f32_of(&res, SYS + 0x28)], [2.0, 2.0, 0.0]));
}

#[test]
fn a_composite_without_transforms_still_gets_them() {
    let template = composite_with_bvh(0);
    assert_eq!(template.u64(SYS + 0x78).unwrap(), 0);
    let res = read(&replace_collision(&template, false, &triangle(), None).unwrap());
    let transforms = res.u64(SYS + 0x78).unwrap();
    assert_ne!(transforms, 0);
    let t = res.bytes(transforms, 64).unwrap();
    assert_eq!(f32::from_le_bytes(t[0..4].try_into().unwrap()), 1.0);
    assert_eq!(f32::from_le_bytes(t[20..24].try_into().unwrap()), 1.0);
    assert_eq!(f32::from_le_bytes(t[40..44].try_into().unwrap()), 1.0);
}

#[test]
fn a_single_bound_in_a_drawable_is_replaced() {
    let template = drawable_with(Some(4));
    let old = template.u64(SYS + 0xC8).unwrap();
    let res = read(&replace_collision(&template, true, &quad(), None).unwrap());
    let at = collision_of(&res, true).unwrap();
    assert_ne!(at, old);
    assert_eq!(res.u8(at + 0x10).unwrap(), kind::BVH);
    let (d, stats) = ybn::parse_at(&res, at).unwrap();
    assert_eq!((stats.bounds, stats.triangles, stats.vertices), (1, 2, 4));
    assert_eq!(stats.materials, [4]);
    assert_eq!(d.meshes.len(), 1);
    check_bvh(&res, at).unwrap();
}

#[test]
fn a_ybn_whose_root_is_no_composite_cannot_get_a_bound() {
    let mut b = Builder::new();
    bvh_bound(&mut b, 0);
    let template = finish(b);
    let message = err_text(replace_collision(&template, false, &triangle(), None));
    assert_eq!(message, "the collision file's root is no composite: it cannot get a new bound");
}

#[test]
fn a_drawable_without_collision_cannot_be_replaced() {
    let message = err_text(replace_collision(&drawable_with(None), true, &triangle(), None));
    assert_eq!(message, "the drawable has no collision");
}

#[test]
fn a_bad_mesh_is_refused_before_anything_is_built() {
    let message = err_text(replace_collision(&composite_with_bvh(0), false, &CollisionMesh::default(), None));
    assert_eq!(message, "the collision has no triangles");
}

#[test]
fn a_template_without_a_mesh_needs_a_donor() {
    let template = composite_with_box();
    let message = err_text(replace_collision(&template, false, &triangle(), None));
    assert_eq!(message, "the original collision has no triangle mesh to copy the structure from (give a donor)");
}

#[test]
fn a_donor_without_a_mesh_is_refused() {
    let template = composite_with_box();
    let donor = composite_with_box();
    let message = err_text(replace_collision(&template, false, &triangle(), Some((&donor, false))));
    assert_eq!(message, "the donor has no triangle mesh collision");
    let ydr = drawable_with(None);
    let message = err_text(replace_collision(&template, false, &triangle(), Some((&ydr, true))));
    assert_eq!(message, "the donor has no triangle mesh collision");
}

#[test]
fn a_donor_lends_its_structure() {
    let template = composite_with_box();
    let donor = composite_with_bvh(11);
    let res = read(&replace_collision(&template, false, &quad(), Some((&donor, false))).unwrap());
    let (_, stats) = ybn::parse(&res).unwrap();
    assert_eq!((stats.bounds, stats.triangles, stats.materials), (2, 2, vec![11]));
    check_bvh(&res, first_child(&res)).unwrap();
    let ydr_donor = drawable_with(Some(12));
    let res = read(&replace_collision(&template, false, &quad(), Some((&ydr_donor, true))).unwrap());
    assert_eq!(ybn::parse(&res).unwrap().1.materials, [12]);
}

#[test]
fn the_template_is_preferred_to_the_donor() {
    let template = composite_with_bvh(2);
    let donor = composite_with_bvh(11);
    let res = read(&replace_collision(&template, false, &triangle(), Some((&donor, false))).unwrap());
    assert_eq!(ybn::parse(&res).unwrap().1.materials, [2]);
}
