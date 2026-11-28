use rage_formats::drawable::Mesh;
use rage_formats::math;

use super::super::*;
use super::support::*;

fn skinned_mesh() -> Mesh {
    Mesh {
        positions: vec![[0.0; 3]; 2],
        bone_indices: vec![[1, 2, 3, 4], [5, 6, 7, 8]],
        bone_weights: vec![[0.5, 0.5, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]],
        ..Mesh::default()
    }
}

fn vertex(x: f32, y: f32, z: f32) -> Vertex {
    Vertex {
        pos: [x, y, z],
        normal: [0; 4],
        uv: [0.0; 2],
        weights: [0; 4],
        joints: [0; 4],
        uv1: [0.0; 2],
        shading: [0; 4],
    }
}

#[test]
fn the_buffers_have_the_layout_the_shader_reads() {
    assert_eq!(size_of::<Vertex>(), 48);
    assert_eq!(size_of::<SpriteVertex>(), 36);
    assert_eq!(size_of::<GpuLight>(), 48);
    assert_eq!(size_of::<Instance>(), 80);
    assert_eq!(size_of::<Globals>(), 64 + 16 + MAX_LIGHTS * 48 + 9 * 16);
}

#[test]
fn the_shader_gets_its_bone_count() {
    let source = shader_source(64);
    assert!(!source.contains("{BONES}") && !source.contains("{LAST_BONE}"));
    assert!(source.contains("63u"));
    assert!(shader_source(MAX_BONES).contains("1023u"));
}

#[test]
fn normals_are_scaled_to_127() {
    assert_eq!(small_normal([0.0, 0.0, 2.0]), [0, 0, 127, 0]);
    assert_eq!(small_normal([3.0, 4.0, 0.0]), [76, 102, 0, 0]);
    assert_eq!(small_normal([-1.0, 0.0, 0.0]), [-127, 0, 0, 0]);
}

#[test]
fn a_normal_without_length_stays_zero() {
    assert_eq!(small_normal([0.0; 3]), [0; 4]);
}

#[test]
fn weights_are_clamped_and_scaled_to_255() {
    assert_eq!(small_weights([0.5, 1.0, -1.0, 2.0]), [128, 255, 0, 255]);
}

#[test]
fn a_part_on_a_bone_is_skinned_to_that_bone_alone() {
    let mesh = skinned_mesh();
    assert_eq!(skin_weights(Some(9), &mesh, 0), [255, 0, 0, 0]);
    assert_eq!(skin_joints(Some(9), &mesh, 0), [9, 0, 0, 0]);
}

#[test]
fn a_free_part_uses_the_skinning_of_its_mesh() {
    let mesh = skinned_mesh();
    assert_eq!(skin_weights(None, &mesh, 0), [128, 128, 0, 0]);
    assert_eq!(skin_weights(None, &mesh, 1), [255, 0, 0, 0]);
    assert_eq!(skin_joints(None, &mesh, 1), [5, 6, 7, 8]);
}

#[test]
fn a_free_part_with_a_mismatched_skin_is_not_skinned() {
    let mut mesh = skinned_mesh();
    mesh.bone_weights.pop();
    assert_eq!(skin_weights(None, &mesh, 0), [0; 4]);
    assert_eq!(skin_joints(None, &mesh, 0), [0; 4]);
}

fn textured_mesh() -> Mesh {
    Mesh {
        positions: vec![[1.0, 0.0, 0.0], [0.0, 2.0, 0.0]],
        normals: vec![[1.0, 0.0, 0.0], [0.0, 0.0, 5.0]],
        uvs: vec![[0.1, 0.2], [0.3, 0.4]],
        uvs1: vec![[0.5, 0.6], [0.7, 0.8]],
        ..Mesh::default()
    }
}

#[test]
fn vertices_are_placed_by_the_part() {
    let part = part(at([10.0, 20.0, 30.0]), None);
    let v = placed_vertices(&part, &textured_mesh(), false);
    assert_eq!(v.len(), 2);
    assert_eq!(v[0].pos, [11.0, 20.0, 30.0]);
    assert_eq!(v[1].pos, [10.0, 22.0, 30.0]);
    assert_eq!(v[1].normal, [0, 0, 127, 0]);
    assert_eq!(v[0].uv, [0.1, 0.2]);
}

#[test]
fn a_turned_part_turns_the_normals_too() {
    let quarter = [0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2];
    let part = part(math::from_trs([0.0; 3], quarter, [1.0; 3]), None);
    let v = placed_vertices(&part, &textured_mesh(), false);
    assert_eq!(v[0].normal, [0, 127, 0, 0]);
}

#[test]
fn the_second_uv_set_is_used_unless_the_layer_runs_like_the_first() {
    let part = part(math::IDENTITY, None);
    assert_eq!(placed_vertices(&part, &textured_mesh(), false)[1].uv1, [0.7, 0.8]);
    assert_eq!(placed_vertices(&part, &textured_mesh(), true)[1].uv1, [0.3, 0.4]);
}

#[test]
fn missing_uv_sets_and_normals_are_zero() {
    let part = part(math::IDENTITY, None);
    let mesh = Mesh { positions: vec![[1.0; 3]], uvs1: vec![[0.5; 2]], ..Mesh::default() };
    let v = placed_vertices(&part, &mesh, false);
    assert_eq!((v[0].normal, v[0].uv, v[0].uv1), ([0; 4], [0.0; 2], [0.5; 2]));
    let layered_without_uv = placed_vertices(&part, &mesh, true);
    assert_eq!(layered_without_uv[0].uv1, [0.0; 2]);
    let bare = Mesh { positions: vec![[1.0; 3]], ..Mesh::default() };
    assert_eq!(placed_vertices(&part, &bare, false)[0].uv1, [0.0; 2]);
}

#[test]
fn uv_sets_of_the_wrong_length_are_ignored() {
    let part = part(math::IDENTITY, None);
    let mesh =
        Mesh { positions: vec![[0.0; 3]; 2], uvs: vec![[1.0; 2]], normals: vec![[0.0, 1.0, 0.0]], ..Mesh::default() };
    let v = placed_vertices(&part, &mesh, false);
    assert!(v.iter().all(|v| v.uv == [0.0; 2] && v.normal == [0; 4]));
}

#[test]
fn shading_defaults_to_full_where_the_mesh_has_none() {
    let part = part(math::IDENTITY, None);
    let mesh = Mesh { positions: vec![[0.0; 3]; 2], shading: vec![[1, 2, 3, 4]], ..Mesh::default() };
    let v = placed_vertices(&part, &mesh, false);
    assert_eq!((v[0].shading, v[1].shading), ([1, 2, 3, 4], [255; 4]));
}

#[test]
fn a_part_on_a_bone_gives_its_vertices_that_bone() {
    let v = placed_vertices(&part(math::IDENTITY, Some(7)), &skinned_mesh(), false);
    assert!(v.iter().all(|v| v.joints == [7, 0, 0, 0] && v.weights == [255, 0, 0, 0]));
}

#[test]
fn the_sphere_around_vertices_is_centred_in_their_box() {
    let (centre, radius) = bounding_sphere(&[vertex(0.0, 0.0, 0.0), vertex(2.0, 4.0, 4.0), vertex(1.0, 1.0, 1.0)]);
    assert_eq!(centre, [1.0, 2.0, 2.0]);
    assert_eq!(radius, 3.0);
}

#[test]
fn the_sphere_around_one_vertex_has_no_size() {
    assert_eq!(bounding_sphere(&[vertex(3.0, -2.0, 1.0)]), ([3.0, -2.0, 1.0], 0.0));
}

#[test]
fn pictures_are_halved_with_rounding_to_the_nearest() {
    let pixel = |a: u8, b: u8, c: u8, d: u8| [[a, 0, 0, 0], [b, 0, 0, 0], [c, 0, 0, 0], [d, 0, 0, 0]].concat();
    assert_eq!(halved(2, 2, &pixel(0, 0, 0, 1)).2[0], 0);
    assert_eq!(halved(2, 2, &pixel(0, 0, 1, 1)).2[0], 1);
    assert_eq!(halved(2, 2, &pixel(255, 255, 255, 254)).2[0], 255);
}

#[test]
fn a_picture_of_one_pixel_stays_one_pixel() {
    assert_eq!(halved(1, 1, &[9, 8, 7, 6]), (1, 1, vec![9, 8, 7, 6]));
}

#[test]
fn an_odd_picture_loses_its_last_row_and_column() {
    let mut rgba = Vec::new();
    for v in 0..9u8 {
        rgba.extend_from_slice(&[v * 10, 0, 0, 255]);
    }
    let (w, h, half) = halved(3, 3, &rgba);
    assert_eq!((w, h), (1, 1));
    assert_eq!(half, vec![20, 0, 0, 255]);
}

#[test]
fn a_picture_one_pixel_high_is_halved_in_width_only() {
    let (w, h, half) = halved(4, 1, &[0, 0, 0, 0, 100, 0, 0, 0, 40, 0, 0, 0, 60, 0, 0, 0]);
    assert_eq!((w, h), (2, 1));
    assert_eq!(half, vec![50, 0, 0, 0, 50, 0, 0, 0]);
}
