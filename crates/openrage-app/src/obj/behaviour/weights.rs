use super::super::*;
use rage_formats::drawable::Mesh;

fn mesh(points: &[([f32; 3], u16)]) -> Mesh {
    Mesh {
        positions: points.iter().map(|p| p.0).collect(),
        bone_indices: points.iter().map(|p| [p.1, 0, 0, 0]).collect(),
        bone_weights: vec![[1.0, 0.0, 0.0, 0.0]; points.len()],
        ..Default::default()
    }
}

fn bone_at(w: &Weights, p: [f32; 3]) -> u16 {
    w.nearest(p).bones[0]
}

#[test]
fn meshes_without_bones_give_no_weights() {
    assert!(Weights::from_meshes(&[]).is_none());
    assert!(Weights::from_meshes(&[Mesh::default()]).is_none());
    let unskinned = Mesh { positions: vec![[0.0; 3]; 3], ..Default::default() };
    assert!(Weights::from_meshes(&[unskinned]).is_none());
}

#[test]
fn a_mesh_whose_bone_lists_do_not_match_its_vertices_is_skipped() {
    let mut bad = mesh(&[([0.0; 3], 9), ([1.0; 3], 9)]);
    bad.bone_weights.pop();
    let good = mesh(&[([5.0, 5.0, 5.0], 3)]);
    let w = Weights::from_meshes(&[bad, good]).unwrap();
    assert_eq!(bone_at(&w, [0.0; 3]), 3);
}

#[test]
fn vertices_that_are_not_finite_are_skipped() {
    let m = mesh(&[([f32::NAN, 0.0, 0.0], 8), ([f32::INFINITY, 0.0, 0.0], 8), ([1.0, 1.0, 1.0], 2)]);
    let w = Weights::from_meshes(&[m]).unwrap();
    assert_eq!(bone_at(&w, [0.0, 0.0, 0.0]), 2);
}

#[test]
fn a_single_vertex_is_always_the_nearest() {
    let w = Weights::from_meshes(&[mesh(&[([1.0, 2.0, 3.0], 7)])]).unwrap();
    assert_eq!(bone_at(&w, [1.0, 2.0, 3.0]), 7);
    assert_eq!(bone_at(&w, [-50.0, 9.0, 0.0]), 7);
}

#[test]
fn the_nearest_vertex_wins_over_several_meshes() {
    let a = mesh(&[([0.0, 0.0, 0.0], 1), ([10.0, 0.0, 0.0], 2)]);
    let b = mesh(&[([0.0, 10.0, 0.0], 3), ([10.0, 10.0, 10.0], 4)]);
    let w = Weights::from_meshes(&[a, b]).unwrap();
    assert_eq!(bone_at(&w, [1.0, 1.0, 0.0]), 1);
    assert_eq!(bone_at(&w, [9.0, 1.0, 0.0]), 2);
    assert_eq!(bone_at(&w, [1.0, 9.0, 0.0]), 3);
    assert_eq!(bone_at(&w, [9.0, 9.0, 9.0]), 4);
}

#[test]
fn a_point_far_from_the_cells_still_finds_the_nearest_vertex() {
    let points: Vec<_> = (0..64).map(|i| ([(i % 4) as f32, (i / 4 % 4) as f32, (i / 16) as f32], i as u16)).collect();
    let w = Weights::from_meshes(&[mesh(&points)]).unwrap();
    assert_eq!(bone_at(&w, [1000.0, 0.0, 0.0]), 3);
    assert_eq!(bone_at(&w, [-1000.0, -1000.0, -1000.0]), 0);
    assert_eq!(bone_at(&w, [2.1, 1.9, 3.2]), 2 + 4 * 2 + 16 * 3);
}

#[test]
fn the_blend_carries_all_four_bones_and_weights() {
    let m = Mesh {
        positions: vec![[0.0; 3]],
        bone_indices: vec![[1, 2, 3, 4]],
        bone_weights: vec![[0.4, 0.3, 0.2, 0.1]],
        ..Default::default()
    };
    let blend = Weights::from_meshes(&[m]).unwrap().nearest([0.0; 3]);
    assert_eq!((blend.bones, blend.weights), ([1, 2, 3, 4], [0.4, 0.3, 0.2, 0.1]));
}
