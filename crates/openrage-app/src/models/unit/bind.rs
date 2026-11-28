use rage_core::hash::joaat;
use rage_formats::drawable::Mesh;
use rage_formats::math;

use super::support::{bone, close, drawable, shader, skeleton, triangle};
use crate::models::{
    bind_cloth, bind_pinned, body_segments, fit_to_skeleton, is_cloth_shader, nearest_bones, skin_mesh,
};

fn body() -> rage_formats::drawable::Skeleton {
    skeleton(vec![
        bone("SKEL_ROOT", 0, -1, [0.0; 3]),
        bone("SKEL_Pelvis", 1, 0, [0.0, 0.0, 1.0]),
        bone("SKEL_Spine", 2, 1, [0.0, 0.0, 0.5]),
        bone("SKEL_L_Finger0", 3, 2, [0.0, 0.1, 0.0]),
        bone("SKEL_L_Toe0", 4, 1, [0.0, 0.1, 0.0]),
        bone("MH_Hair", 5, 2, [0.0, 0.0, 0.2]),
    ])
}

fn skinned(positions: Vec<[f32; 3]>, bone: u16) -> Mesh {
    let n = positions.len();
    Mesh {
        positions,
        bone_indices: vec![[bone, 0, 0, 0]; n],
        bone_weights: vec![[1.0, 0.0, 0.0, 0.0]; n],
        ..triangle(0)
    }
}

#[test]
fn body_segments_run_from_each_main_bone_to_its_first_main_child() {
    let segments = body_segments(&body());
    assert_eq!(segments, [(1, [0.0, 0.0, 1.0], [0.0, 0.0, 1.5]), (2, [0.0, 0.0, 1.5], [0.0, 0.0, 1.5])]);
}

#[test]
fn a_skeleton_without_main_bones_has_no_segments() {
    assert!(body_segments(&skeleton(vec![bone("SKEL_ROOT", 0, -1, [0.0; 3])])).is_empty());
    assert!(body_segments(&skeleton(Vec::new())).is_empty());
}

#[test]
fn a_vertex_with_one_segment_around_gets_all_its_weight() {
    let (bones, weights) = nearest_bones(&[(7, [0.0; 3], [0.0, 0.0, 1.0])], [0.0, 0.5, 0.5]);
    assert_eq!((bones, weights), ([7, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]));
}

#[test]
fn a_vertex_beyond_the_end_of_a_segment_is_measured_to_its_end_point() {
    let near = (3, [0.0; 3], [0.0, 0.0, 1.0]);
    let far = (4, [5.0, 0.0, 0.0], [5.0, 0.0, 1.0]);
    let (bones, _) = nearest_bones(&[far, near], [0.0, 0.0, 3.0]);
    assert_eq!(bones[..2], [3, 4]);
}

#[test]
fn a_segment_of_zero_length_is_a_point() {
    let (bones, weights) = nearest_bones(&[(5, [1.0; 3], [1.0; 3]), (6, [4.0; 3], [4.0; 3])], [1.0, 1.0, 1.5]);
    assert_eq!(bones[..2], [5, 6]);
    assert!(weights[0] > 0.9 && close(weights[0] + weights[1], 1.0));
}

#[test]
fn only_the_peds_cloth_shaders_are_simulated_cloth() {
    assert!(is_cloth_shader(joaat("ped_cloth")));
    assert!(is_cloth_shader(joaat("ped_cloth_enveff")));
    assert!(!is_cloth_shader(joaat("ped")));
    assert!(!is_cloth_shader(1));
}

#[test]
fn cloth_meshes_are_bound_to_the_nearest_body_bones() {
    let mut d = drawable(
        vec![shader(joaat("ped_cloth"), &[]), shader(joaat("ped"), &[])],
        vec![skinned(vec![[0.0, 0.0, 1.1]], 9), Mesh { shader: 1, ..skinned(vec![[0.0, 0.0, 1.1]], 9) }],
    );
    bind_cloth(&mut d, &body());
    let cloth = &d.meshes[0];
    assert_eq!(cloth.bone_indices[0][..2], [1, 2]);
    assert!(cloth.bone_weights[0][0] > cloth.bone_weights[0][1]);
    assert!(close(cloth.bone_weights[0].iter().sum(), 1.0));
    assert_eq!(d.meshes[1].bone_indices[0], [9, 0, 0, 0]);
}

#[test]
fn nothing_is_bound_without_cloth_or_without_body_bones() {
    let mut plain = drawable(vec![shader(joaat("ped"), &[])], vec![skinned(vec![[0.0; 3]], 9)]);
    bind_cloth(&mut plain, &body());
    assert_eq!(plain.meshes[0].bone_indices[0][0], 9);
    let mut cloth = drawable(vec![shader(joaat("ped_cloth"), &[])], vec![skinned(vec![[0.0; 3]], 9)]);
    bind_cloth(&mut cloth, &skeleton(vec![bone("SKEL_ROOT", 0, -1, [0.0; 3])]));
    assert_eq!(cloth.meshes[0].bone_indices[0][0], 9);
}

#[test]
fn vertices_pinned_to_the_root_move_to_the_nearest_body_bones() {
    let mut d = drawable(Vec::new(), vec![skinned(vec![[0.0, 0.0, 1.4], [0.0, 0.0, 1.4]], 0)]);
    d.meshes[0].bone_indices[1] = [2, 0, 0, 0];
    bind_pinned(&mut d, &body());
    let mesh = &d.meshes[0];
    assert_eq!(mesh.bone_indices[0][..2], [1, 2]);
    assert!(mesh.bone_weights[0][0] > 0.9);
    assert_eq!(mesh.bone_indices[1], [2, 0, 0, 0]);
    assert_eq!(mesh.bone_weights[1], [1.0, 0.0, 0.0, 0.0]);
}

#[test]
fn a_vertex_mostly_on_the_root_counts_as_pinned_but_one_without_weights_does_not() {
    let mut d = drawable(Vec::new(), vec![skinned(vec![[0.0, 0.0, 1.4]; 2], 0)]);
    d.meshes[0].bone_indices[0] = [0, 2, 0, 0];
    d.meshes[0].bone_weights[0] = [0.6, 0.4, 0.0, 0.0];
    d.meshes[0].bone_weights[1] = [0.0; 4];
    bind_pinned(&mut d, &body());
    assert_eq!(d.meshes[0].bone_indices[0][..2], [1, 2]);
    assert_eq!(d.meshes[0].bone_indices[1], [0, 0, 0, 0]);
    assert_eq!(d.meshes[0].bone_weights[1], [0.0; 4]);
}

#[test]
fn fitting_binds_cloth_and_pinned_vertices_of_a_part() {
    let d = drawable(vec![shader(joaat("ped_cloth"), &[])], vec![skinned(vec![[0.0, 0.0, 1.1]], 3)]);
    let mut parts = vec![("skirt".to_owned(), d)];
    fit_to_skeleton(&mut parts, &body());
    assert_eq!(parts[0].1.meshes[0].bone_indices[0][..2], [1, 2]);
}

fn lifted() -> Vec<math::Mat4> {
    vec![
        math::IDENTITY,
        math::from_trs([0.0, 0.0, 2.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]),
        math::rotation_z(std::f32::consts::FRAC_PI_2),
    ]
}

#[test]
fn skinning_bakes_a_pose_into_positions_and_normals() {
    let mut mesh = Mesh {
        positions: vec![[1.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
        normals: vec![[1.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
        bone_indices: vec![[1, 0, 0, 0], [2, 0, 0, 0]],
        bone_weights: vec![[1.0, 0.0, 0.0, 0.0]; 2],
        ..Default::default()
    };
    skin_mesh(&mut mesh, &lifted());
    assert!(mesh.positions[0].iter().zip([1.0, 0.0, 2.0]).all(|(a, b)| close(*a, b)));
    assert!(mesh.positions[1].iter().zip([0.0, 1.0, 0.0]).all(|(a, b)| close(*a, b)));
    assert!(mesh.normals[0].iter().zip([1.0, 0.0, 0.0]).all(|(a, b)| close(*a, b)));
    assert!(mesh.normals[1].iter().zip([0.0, 1.0, 0.0]).all(|(a, b)| close(*a, b)));
}

#[test]
fn a_mesh_whose_skin_data_does_not_match_its_vertices_is_left_alone() {
    let mut mesh = Mesh {
        positions: vec![[1.0, 0.0, 0.0], [2.0, 0.0, 0.0]],
        bone_indices: vec![[1, 0, 0, 0]],
        bone_weights: vec![[1.0, 0.0, 0.0, 0.0]; 2],
        ..Default::default()
    };
    skin_mesh(&mut mesh, &lifted());
    assert_eq!(mesh.positions, [[1.0, 0.0, 0.0], [2.0, 0.0, 0.0]]);
}

#[test]
fn normals_of_a_different_count_and_zero_normals_are_kept() {
    let mut mesh = Mesh {
        positions: vec![[1.0, 0.0, 0.0]],
        normals: vec![[0.0; 3]],
        bone_indices: vec![[1, 0, 0, 0]],
        bone_weights: vec![[1.0, 0.0, 0.0, 0.0]],
        ..Default::default()
    };
    skin_mesh(&mut mesh, &lifted());
    assert_eq!(mesh.normals, [[0.0; 3]]);
    mesh.normals.push([0.0, 0.0, 1.0]);
    skin_mesh(&mut mesh, &lifted());
    assert_eq!(mesh.normals, [[0.0; 3], [0.0, 0.0, 1.0]]);
}
