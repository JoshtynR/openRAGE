use super::support::{err_text, quad, quad_pair, triangle};
use super::*;

#[test]
fn a_mesh_without_triangles_is_refused() {
    let none = CollisionMesh { positions: vec![[0.0; 3]; 3], ..Default::default() };
    assert_eq!(err_text(check_mesh(&none)), "the collision has no triangles");
    let partial = CollisionMesh { positions: vec![[0.0; 3]; 4], indices: vec![0, 1, 2, 3], ..Default::default() };
    assert_eq!(err_text(check_mesh(&partial)), "the collision has no triangles");
}

#[test]
fn a_triangle_pointing_at_a_missing_vertex_is_refused() {
    let mesh = CollisionMesh { positions: vec![[0.0; 3]; 3], indices: vec![0, 1, 3], ..Default::default() };
    assert_eq!(err_text(check_mesh(&mesh)), "the collision has triangles pointing at missing vertices");
}

#[test]
fn a_material_list_of_the_wrong_length_is_refused() {
    let mesh = CollisionMesh { materials: vec![None, None], ..triangle() };
    assert_eq!(err_text(check_mesh(&mesh)), "the collision has a material list of the wrong length");
}

#[test]
fn positions_that_are_not_numbers_are_refused() {
    for bad_value in [f32::NAN, f32::INFINITY] {
        let mut mesh = triangle();
        mesh.positions[1][2] = bad_value;
        assert_eq!(err_text(check_mesh(&mesh)), "the collision has positions that are not numbers");
    }
}

#[test]
fn a_valid_mesh_passes_the_check() {
    check_mesh(&triangle()).unwrap();
    check_mesh(&CollisionMesh { materials: vec![Some(1)], ..triangle() }).unwrap();
}

#[test]
fn a_triangle_is_quantized_around_its_centre() {
    let g = build_geometry(&triangle(), 0).unwrap();
    assert_eq!(g.min, [0.0, 0.0, 0.0]);
    assert_eq!(g.max, [2.0, 2.0, 0.0]);
    assert_eq!(g.centre, [1.0, 1.0, 0.0]);
    assert_eq!(g.quantum, [2.0 / 65534.0, 2.0 / 65534.0, 1e-6]);
    assert_eq!(g.vertices, [[-32767, -32767, 0], [32767, -32767, 0], [-32767, 32767, 0]]);
    assert_eq!(g.polygons.len(), 1);
    let (corners, area, neighbours, material) = g.polygons[0];
    assert_eq!(corners, [0, 1, 2]);
    assert!((area - 2.0).abs() < 1e-3, "{area}");
    assert_eq!(neighbours, [-1, -1, -1]);
    assert_eq!(material, 0);
    assert_eq!(g.nodes.len(), 1);
    assert_eq!((g.nodes[0].item, g.nodes[0].count), (0, 1));
    assert_eq!(g.subtrees, [(0, 1)]);
}

#[test]
fn neighbours_are_the_polygons_across_an_edge() {
    let g = build_geometry(&quad(), 0).unwrap();
    assert_eq!(g.vertices.len(), 4);
    assert_eq!(g.polygons[0].0, [0, 1, 2]);
    assert_eq!(g.polygons[1].0, [0, 2, 3]);
    assert_eq!(g.polygons[0].2, [-1, -1, 1]);
    assert_eq!(g.polygons[1].2, [0, -1, -1]);
}

#[test]
fn equal_places_share_one_vertex() {
    let mesh = CollisionMesh {
        positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]],
        indices: vec![0, 1, 2, 3, 4, 5],
        ..Default::default()
    };
    let g = build_geometry(&mesh, 0).unwrap();
    assert_eq!(g.vertices.len(), 4);
    assert_eq!(g.polygons[1].0, [1, 2, 3]);
    assert_eq!(g.polygons[0].2[1], 1, "the edge between the two triangles");
}

#[test]
fn materials_without_a_type_get_the_default() {
    let mesh = CollisionMesh { materials: vec![Some(7), None, Some(7)], ..quad_pair() };
    let g = build_geometry(&mesh, 5).unwrap();
    assert_eq!(g.materials, [7, 5]);
    assert_eq!(g.polygons.iter().map(|p| p.3).collect::<Vec<_>>(), [0, 1, 0]);
    let plain = build_geometry(&quad(), 9).unwrap();
    assert_eq!(plain.materials, [9]);
}

#[test]
fn up_to_255_materials_are_kept() {
    let mut mesh = CollisionMesh { positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], ..Default::default() };
    for m in 0..255u8 {
        mesh.indices.extend([0, 1, 2]);
        mesh.materials.push(Some(m));
    }
    let g = build_geometry(&mesh, 0).unwrap();
    assert_eq!(g.materials.len(), 255);
    assert_eq!(g.polygons.len(), 255);
}

#[test]
fn too_many_triangles_are_refused() {
    let mesh = CollisionMesh { positions: vec![[0.0; 3]; 3], indices: [0, 1, 2].repeat(40000), ..Default::default() };
    assert_eq!(err_text(build_geometry(&mesh, 0)), "the collision has 40000 triangles; at most 32767");
}

#[test]
fn too_many_vertices_are_refused() {
    let mut mesh = CollisionMesh::default();
    for t in 0..11000u32 {
        for k in 0..3 {
            mesh.positions.push([(t * 3 + k) as f32, 0.0, 0.0]);
        }
        mesh.indices.extend([t * 3, t * 3 + 1, t * 3 + 2]);
    }
    assert_eq!(err_text(build_geometry(&mesh, 0)), "the collision has more than 32767 vertices");
}

/// `n` triangles side by side, each of its own material type.
fn strip_of_materials(n: usize) -> CollisionMesh {
    let mut mesh = CollisionMesh::default();
    for i in 0..n {
        let x = i as f32 * 3.0;
        mesh.positions.extend([[x, 0.0, 0.0], [x + 2.0, 0.0, 0.0], [x, 2.0, 0.0]]);
        let at = 3 * i as u32;
        mesh.indices.extend([at, at + 1, at + 2]);
        mesh.materials.push(Some(i as u8));
    }
    mesh
}

#[test]
fn a_mesh_of_every_material_type_is_refused_as_too_many_materials() {
    // The material count is one byte: 255 types fit, all 256 do not.
    assert_eq!(build_geometry(&strip_of_materials(255), 0).unwrap().materials.len(), 255);
    assert_eq!(err_text(build_geometry(&strip_of_materials(256), 0)), "the collision uses more than 255 materials");
}
