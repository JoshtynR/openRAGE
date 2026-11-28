use super::super::{ModelError, parse};
use super::support::*;
use crate::drawable::Mesh;

fn mesh_after(edit: impl Fn(&mut Vec<u8>, &mut Vec<u8>)) -> Mesh {
    let (mut s, mut g) = resource();
    edit(&mut s, &mut g);
    parse(&s, &g).unwrap().remove(0).meshes.remove(0)
}

fn error_after(edit: impl Fn(&mut Vec<u8>, &mut Vec<u8>)) -> ModelError {
    let (mut s, mut g) = resource();
    edit(&mut s, &mut g);
    parse(&s, &g).unwrap_err()
}

fn bad(msg: &str) -> ModelError {
    ModelError::Bad(msg.into())
}

#[test]
fn floats_for_positions_and_coordinates_are_read_as_they_are() {
    let mesh = mesh_after(|_, _| {});
    assert_eq!(mesh.positions[2], [1.0, 1.0, 0.0]);
    assert_eq!(mesh.uvs, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
    assert!(mesh.uvs1.is_empty() && mesh.shading.is_empty() && mesh.bone_indices.is_empty());
    assert_eq!(mesh.normals.len(), 4);
}

#[test]
fn positions_of_an_unknown_kind_are_named() {
    let err = error_after(|s, _| part(s, 0, 0x80, 4, 1));
    assert_eq!(err, bad("positions of an unknown kind (4 bytes, encoding 1)"));
}

#[test]
fn positions_outside_their_buffer_are_an_error() {
    let err = error_after(|s, _| part(s, 0, 0xF0, 12, 6));
    assert_eq!(err, bad("positions outside their buffer"));
}

#[test]
fn positions_that_are_no_numbers_are_an_error() {
    let err = error_after(|_, g| f32s(g, 0x80, &[f32::NAN]));
    assert_eq!(err, bad("positions that are no numbers"));
    let err = error_after(|_, g| f32s(g, 0x84, &[1e9]));
    assert_eq!(err, bad("positions that are no numbers"));
}

fn fixed(axes: u32) -> Mesh {
    mesh_after(|s, g| {
        part(s, 0, 0x80, 8, 16);
        f32s(g, 96, &[1.0, 2.0, 3.0]);
        put(g, 108, &axes.to_le_bytes());
        f32s(g, 112, &[0.5, 0.25, 2.0]);
        let q: u64 = 4 | 2 << 8 | 1 << 32 | 3 << 48;
        for i in 0..4 {
            put(g, 0x80 + i * 8, &q.to_le_bytes());
        }
    })
}

#[test]
fn fixed_point_axes_come_in_three_orders() {
    let p = [1.0 + 0.5 * 2.0, 2.0 + 0.25 * 260.0, 3.0 + 2.0 * 3.0];
    assert_eq!(fixed(0).positions[0], [p[2], p[1], p[0]]);
    assert_eq!(fixed(1).positions[0], [p[1], p[2], p[0]]);
    assert_eq!(fixed(2).positions[0], p);
    assert_eq!(fixed(7).positions[0], p);
}

#[test]
fn fixed_point_with_a_bias_that_is_no_number_is_an_error() {
    let err = error_after(|s, g| {
        part(s, 0, 0x80, 8, 16);
        f32s(g, 96, &[f32::NAN, 0.0, 0.0]);
    });
    assert_eq!(err, bad("positions that are no numbers"));
}

#[test]
fn scaled_texture_coordinates_use_the_buffers_scale() {
    let mesh = mesh_after(|s, g| {
        part(s, 28, 0x40, 4, 38);
        f32s(g, 124, &[4.0]);
        put(g, 0x40, &[0xFF, 0x7F, 0x00, 0x80]);
        put(g, 0x44, &[0x00, 0x00, 0xFF, 0x3F]);
    });
    assert_eq!(mesh.uvs.len(), 4);
    assert_eq!(mesh.uvs[0], [4.0, -4.0]);
    assert!((mesh.uvs[1][1] - 4.0 * 16383.0 / 32767.0).abs() < 1e-6);
    assert_eq!(mesh.uvs[1][0], 0.0);
}

#[test]
fn a_scale_that_is_no_number_counts_as_one() {
    let mesh = mesh_after(|s, g| {
        part(s, 28, 0x40, 4, 38);
        f32s(g, 124, &[f32::NAN]);
        put(g, 0x40, &[0xFF, 0x7F, 0, 0]);
    });
    assert_eq!(mesh.uvs[0], [1.0, 0.0]);
}

#[test]
fn a_second_set_of_coordinates_is_kept_apart() {
    let mesh = mesh_after(|s, g| {
        part(s, 29, 0x40, 8, 16);
        f32s(g, 0x40, &[0.25, 0.75]);
    });
    assert_eq!(mesh.uvs1[0], [0.25, 0.75]);
    assert_eq!(mesh.uvs1.len(), 4);
}

#[test]
fn coordinates_of_an_unknown_kind_or_outside_the_buffer_are_left_out() {
    assert!(mesh_after(|s, _| part(s, 28, 0xB0, 6, 3)).uvs.is_empty());
    assert!(mesh_after(|s, _| part(s, 28, 0xF8, 8, 16)).uvs.is_empty());
}

#[test]
fn the_colour_part_gives_the_shading() {
    let mesh = mesh_after(|s, g| {
        part(s, 24, 0x00, 4, 28);
        for i in 0..4 {
            put(g, i * 4, &[i as u8, 10, 20, 30]);
        }
    });
    assert_eq!(mesh.shading, [[0, 10, 20, 30], [1, 10, 20, 30], [2, 10, 20, 30], [3, 10, 20, 30]]);
}

/// The mesh of a model made for `bones` bones, which names them by hashes `0x100 + number`.
fn weights(edit: impl Fn(&mut Vec<u8>, &mut Vec<u8>), bones: u16) -> Mesh {
    mesh_after(|s, g| {
        s.resize(0x2000, 0);
        put(s, MODEL + 20, &bones.to_le_bytes());
        sys_pointer(s, MODEL + 40, 0x1000);
        for i in 0..usize::from(bones) {
            put(s, 0x1000 + i * 4, &(0x100 + i as u32).to_le_bytes());
        }
        edit(s, g);
    })
}

#[test]
fn eight_bit_weights_and_bone_numbers_keep_the_four_largest_and_are_normalised() {
    let mesh = weights(
        |s, g| {
            part(s, 16, 0x00, 4, 28);
            part(s, 17, 0x10, 4, 28);
            part(s, 20, 0x20, 4, 30);
            part(s, 21, 0x30, 4, 30);
            for i in 0..4 {
                put(g, i * 4, &[10, 20, 0, 100]);
                put(g, 0x10 + i * 4, &[30, 0, 5, 40]);
                put(g, 0x20 + i * 4, &[0, 1, 2, 3]);
                put(g, 0x30 + i * 4, &[4, 5, 6, 7]);
            }
        },
        8,
    );
    assert_eq!(mesh.bone_indices[0], [3, 7, 4, 1]);
    assert_eq!(mesh.bone_hashes, (0x100..0x108).collect::<Vec<u32>>());
    let total = 100.0 + 40.0 + 30.0 + 20.0;
    let expected = [100.0 / total, 40.0 / total, 30.0 / total, 20.0 / total];
    for (got, want) in mesh.bone_weights[0].iter().zip(expected) {
        assert!((got - want).abs() < 1e-6, "{got} {want}");
    }
}

#[test]
fn wide_bone_numbers_use_their_lower_twelve_bits() {
    let mesh = weights(
        |s, g| {
            part(s, 16, 0x00, 4, 28);
            part(s, 20, 0x10, 16, 3);
            for i in 0..4 {
                put(g, i * 4, &[255, 0, 0, 0]);
                put(g, 0x10 + i * 16, &[0x03, 0xF1, 0, 0]);
            }
        },
        0x200,
    );
    assert_eq!(mesh.bone_indices[0], [0x103, 0, 0, 0]);
    assert_eq!(mesh.bone_weights[0], [1.0, 0.0, 0.0, 0.0]);
}

#[test]
fn a_single_bone_without_weights_takes_all_the_weight() {
    let mesh = weights(
        |s, g| {
            part(s, 20, 0x00, 1, 62);
            put(g, 0, &[1, 0, 1, 0]);
        },
        2,
    );
    assert_eq!(mesh.bone_indices, [[1, 0, 0, 0], [0, 0, 0, 0], [1, 0, 0, 0], [0, 0, 0, 0]]);
    assert_eq!(mesh.bone_weights[0], [1.0, 0.0, 0.0, 0.0]);
}

#[test]
fn a_vertex_without_any_weight_leaves_the_mesh_unskinned() {
    let mesh = weights(
        |s, g| {
            part(s, 16, 0x00, 4, 28);
            part(s, 20, 0x10, 4, 30);
            g[..16].fill(0);
            put(g, 0x10, &[1; 16]);
        },
        4,
    );
    assert!(mesh.bone_indices.is_empty() && mesh.bone_weights.is_empty());
}

#[test]
fn a_bone_beyond_the_models_count_leaves_the_mesh_unskinned() {
    let edit = |s: &mut Vec<u8>, g: &mut Vec<u8>| {
        part(s, 16, 0x00, 4, 28);
        part(s, 20, 0x10, 4, 30);
        for i in 0..4 {
            put(g, i * 4, &[255, 0, 0, 0]);
            put(g, 0x10 + i * 4, &[2, 0, 0, 0]);
        }
    };
    assert!(weights(edit, 2).bone_indices.is_empty());
    assert_eq!(weights(edit, 3).bone_indices[0], [2, 0, 0, 0]);
}

#[test]
fn skinning_parts_of_other_sizes_are_ignored() {
    let mesh = weights(
        |s, g| {
            part(s, 16, 0x00, 8, 28);
            part(s, 20, 0x10, 4, 30);
            g[..16].fill(9);
        },
        4,
    );
    assert!(mesh.bone_indices.is_empty());
}

#[test]
fn normals_follow_the_triangles() {
    let mesh = mesh_after(|_, g| f32s(g, 0x80 + 2 * 12 + 8, &[1.0]));
    assert!(mesh.normals.iter().all(|n| n.iter().all(|v| v.is_finite())));
    let flat = mesh_after(|_, _| {});
    assert_eq!(flat.normals[0], [0.0, 0.0, 1.0]);
}
