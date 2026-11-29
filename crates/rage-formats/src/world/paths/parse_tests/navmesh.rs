use super::super::*;
use super::support::*;

#[test]
fn the_surface_kind_follows_the_flags_in_priority_order() {
    let kind = |flags0, flags1| ynv_kind(&polygon(flags0, 3, 0, flags1));
    assert_eq!(kind(0, 0), part::GROUND);
    assert_eq!(kind(0x80, 0), part::WATER);
    assert_eq!(kind(0, 0x2000), part::WATER);
    assert_eq!(kind(0x80, 0x400), part::WATER);
    assert_eq!(kind(0, 0x1000), part::TRAIN_TRACK);
    assert_eq!(kind(0, 0x1400), part::TRAIN_TRACK);
    assert_eq!(kind(0, 0x400), part::ROAD);
    assert_eq!(kind(0x4, 0x400), part::ROAD);
    assert_eq!(kind(0x4, 0), part::PAVEMENT);
    assert_eq!(kind(0x4, 0x40), part::PAVEMENT);
    assert_eq!(kind(0, 0x40), part::INTERIOR);
    assert_eq!(kind(0x40, 0x40), part::INTERIOR);
    assert_eq!(kind(0x40, 0), part::STEEP);
}

#[test]
fn corners_skip_missing_vertices_and_ranges_past_the_indices() {
    let verts = [[0.0; 3], [1.0; 3], [2.0; 3]];
    let indices = [0u16, 1, 2, 9];
    assert_eq!(ynv_corners(&polygon(0, 3, 0, 0), &indices, &verts), [[0.0; 3], [1.0; 3], [2.0; 3]]);
    assert_eq!(ynv_corners(&polygon(0, 2, 2, 0), &indices, &verts), [[2.0; 3]]);
    assert!(ynv_corners(&polygon(0, 3, 2, 0), &indices, &verts).is_empty());
    assert!(ynv_corners(&polygon(0, 4, 2, 0), &indices, &verts).is_empty());
    assert!(ynv_corners(&polygon(0, 1, 10, 0), &indices, &verts).is_empty());
}

#[test]
fn a_nav_mesh_is_fanned_into_triangles_by_kind() {
    let mut m = nav_base();
    m.vec3(0x800, [100.0, 200.0, 5.0]);
    m.ptr(0x120, 0x800);
    m.ptr(0x70, VERTS_LIST);
    paged(&mut m, VERTS_LIST, &[(DATA, 4)], PART_TABLES);
    put_vertices(&mut m, DATA);
    m.ptr(0x80, INDEX_LIST);
    paged(&mut m, INDEX_LIST, &[(DATA + 0x40, 4), (DATA + 0x60, 3)], PART_TABLES + 0x20);
    for (i, v) in [0u16, 1, 2, 3].iter().enumerate() {
        m.u16(DATA + 0x40 + i * 2, *v);
    }
    for (i, v) in [0u16, 2, 3].iter().enumerate() {
        m.u16(DATA + 0x60 + i * 2, *v);
    }
    m.ptr(0x118, POLY_LIST);
    let polys = [
        polygon(0, 4, 0, 0),
        polygon(0, 3, 4, 0x400),
        polygon(0, 2, 0, 0),
        polygon(0, 3, 50, 0),
        polygon(0, 3, 2, 0x1000),
    ];
    paged(&mut m, POLY_LIST, &[(DATA + 0x100, polys.len() as u32)], PART_TABLES + 0x40);
    for (i, p) in polys.iter().enumerate() {
        m.put(DATA + 0x100 + i * 48, p);
    }
    let (d, stats) = parse_ynv(&m.res()).unwrap();
    assert_eq!(stats.polygons, 3);
    assert_eq!(d.name, "nav mesh");
    assert_eq!(labels(&d), ["Walkable ground", "Road", "Train track"]);
    assert_eq!(indices_of(&d, part::GROUND), 6);
    assert_eq!(indices_of(&d, part::ROAD), 3);
    assert_eq!(indices_of(&d, part::TRAIN_TRACK), 3);
    let lift = 5.0f32 + 0.05;
    assert_eq!(d.meshes[0].positions[0], [100.0, 200.0, lift]);
    assert_eq!(d.meshes[0].positions[1], [110.0, 200.0, lift]);
    assert_eq!(d.meshes[0].positions[2], [110.0, 210.0, lift]);
    assert_eq!(d.bounds_min, [100.0, 200.0, lift]);
    assert_eq!(d.bounds_max, [110.0, 210.0, lift]);
}

#[test]
fn a_nav_mesh_without_lists_is_empty() {
    let (d, stats) = parse_ynv(&nav_base().res()).unwrap();
    assert!(d.meshes.is_empty());
    assert_eq!(stats.polygons, 0);
}

#[test]
fn a_nav_mesh_part_outside_the_resource_is_an_error() {
    let mut m = nav_base();
    m.ptr(0x70, VERTS_LIST);
    paged(&mut m, VERTS_LIST, &[(0x8000, 4)], PART_TABLES);
    assert!(matches!(parse_ynv(&m.res()), Err(ResourceError::OutOfBounds { .. })));
}

#[test]
fn a_gta_vi_nav_mesh_reads_polygons_with_their_first_index() {
    let polys = [4, (1 << 4) | 3, 2];
    let (d, stats) = parse_nv6(nv6(&polys, &[0, 1, 2, 3])).unwrap();
    assert_eq!(stats.polygons, 2);
    assert_eq!(d.name, "nav mesh");
    assert_eq!(labels(&d), ["Walkable ground"]);
    assert_eq!(indices_of(&d, part::GROUND), 9);
    let lift = 3.0f32 + 0.05;
    assert_eq!(d.meshes[0].positions[0], [-2.0, 0.0, lift]);
    assert_eq!(d.meshes[0].positions[1], [2.0, 0.0, lift]);
}

#[test]
fn a_gta_vi_polygon_with_an_unknown_vertex_is_an_error() {
    match parse_nv6(nv6(&[3], &[0, 1, 7])) {
        Err(ResourceError::Format(m)) => assert_eq!(m, "a polygon names no vertex"),
        other => panic!("{other:?}"),
    }
    assert!(parse_nv6(nv6(&[0x103], &[0, 1, 2])).is_err());
}

#[test]
fn a_gta_vi_nav_mesh_cut_short_is_an_error() {
    assert!(parse_nv6(vec![0; 0x40]).is_err());
}
