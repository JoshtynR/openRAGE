use super::support::*;

/// Stride 28: position, uv, four weights, four bone numbers.
fn skinned(m: &mut [u8], g: &mut Vec<u8>, flag: u8) {
    put(m, VB + 0x0C, 28);
    put(m, DECL, 1 | 1 << 1 | 1 << 2 | 1 << 6);
    put(m, DECL + 8, 6 | 9 << 4 | 8 << 8 | 5 << 24);
    m[MODEL + 0x15] = flag;
    g.resize(0x200, 0);
    for i in 0..3 {
        let mut vertex = [0u8; 28];
        vertex[12..20].copy_from_slice(&[255, 128, 0, 0, 0, 1, 2, i as u8]);
        g[i * 28..i * 28 + 28].copy_from_slice(&vertex);
    }
    put(m, GEOMETRY + 0x38, S + 0x680);
    put16(m, GEOMETRY + 0x3E, 3);
    put16(m, 0x680, 10);
    put16(m, 0x682, 11);
    put16(m, 0x684, 12);
    put(m, IB + 0x08, G + 0x100);
    g[0x100..0x106].copy_from_slice(&[0, 0, 1, 0, 2, 0]);
}

#[test]
fn a_list_of_too_many_entries_is_refused() {
    let msg = error_after(|m, _| put16(m, 0x204, 5000));
    assert_eq!(msg, "implausible list of 5000 entries");
}

#[test]
fn a_model_list_without_a_pointer_has_no_models() {
    let d = parse_after(|m, _| put(m, 0x200, 0)).unwrap();
    assert!(d.meshes.is_empty());
}

#[test]
fn a_model_that_is_null_is_skipped() {
    let d = parse_after(|m, _| put(m, 0x210, 0)).unwrap();
    assert!(d.meshes.is_empty());
}

#[test]
fn the_next_level_of_detail_is_used_when_the_first_has_no_meshes() {
    let d = parse_after(|m, _| {
        put(m, 0x44, S + 0x200);
        put(m, 0x40, S + 0x1F0);
        put16(m, 0x1F4, 0);
    })
    .unwrap();
    assert_eq!(d.meshes.len(), 1);
}

#[test]
fn only_the_first_level_with_meshes_is_read() {
    let d = parse_after(|m, _| put(m, 0x44, S + 0x200)).unwrap();
    assert_eq!(d.meshes.len(), 1);
}

#[test]
fn vertex_buffers_with_an_impossible_stride_are_refused() {
    for stride in [0u32, 257] {
        let msg = error_after(|m, _| put(m, VB + 0x0C, stride));
        assert_eq!(msg, "implausible vertex buffer", "{stride}");
    }
}

#[test]
fn vertices_need_positions() {
    let msg = error_after(|m, _| put(m, DECL, 1 << 6));
    assert_eq!(msg, "vertices without positions");
}

#[test]
fn a_position_must_fit_the_stride() {
    let msg = error_after(|m, _| put(m, VB + 0x0C, 8));
    assert_eq!(msg, "position outside vertex");
}

#[test]
fn an_unknown_component_type_is_named() {
    let msg = error_after(|m, _| put(m, DECL + 8, 4 | 5 << 24));
    assert_eq!(msg, "unknown vertex component type 4");
}

#[test]
fn indices_must_stay_inside_the_vertex_buffer() {
    let msg = error_after(|_, g| put16(g, 62, 3));
    assert_eq!(msg, "index outside the vertex buffer");
}

#[test]
fn vertex_data_beyond_the_graphics_part_is_an_error() {
    assert!(parse_after(|_, g| g.truncate(0x20)).is_err());
}

#[test]
fn an_index_count_that_is_not_a_multiple_of_three_drops_the_rest() {
    let d = parse_after(|m, _| put(m, IB + 0x04, 2)).unwrap();
    assert!(d.meshes[0].indices.is_empty());
    let d = parse_after(|m, g| {
        put(m, IB + 0x04, 3);
        put16(g, 60, 2);
    })
    .unwrap();
    assert_eq!(d.meshes[0].indices, [2, 1, 2]);
}

#[test]
fn the_shader_index_of_a_geometry_comes_from_the_models_mapping() {
    let d = parse_after(|m, _| put16(m, 0x258, 3)).unwrap();
    assert_eq!(d.meshes[0].shader, 3);
    let d = parse_after(|m, _| put(m, MODEL + 0x10, 0)).unwrap();
    assert_eq!(d.meshes[0].shader, 0);
}

#[test]
fn skinned_geometries_map_their_bone_numbers_through_the_bone_table() {
    let d = parse_after(|m, g| skinned(m, g, 1)).unwrap();
    let mesh = &d.meshes[0];
    assert_eq!(mesh.bone_indices.len(), 3);
    assert_eq!(mesh.bone_indices[0], [10, 11, 12, 10]);
    assert_eq!(mesh.bone_indices[2], [10, 11, 12, 12]);
    assert!((mesh.bone_weights[0][0] - 1.0).abs() < 1e-6);
    assert!((mesh.bone_weights[0][1] - 128.0 / 255.0).abs() < 1e-6);
}

#[test]
fn bone_numbers_beyond_the_table_become_zero() {
    let d = parse_after(|m, g| {
        skinned(m, g, 1);
        g[16 + 3] = 9;
    })
    .unwrap();
    assert_eq!(d.meshes[0].bone_indices[0], [10, 11, 12, 0]);
}

#[test]
fn without_a_bone_table_the_numbers_are_kept() {
    let d = parse_after(|m, g| {
        skinned(m, g, 1);
        put(m, GEOMETRY + 0x38, 0);
    })
    .unwrap();
    assert_eq!(d.meshes[0].bone_indices[0], [0, 1, 2, 0]);
}

#[test]
fn a_model_not_flagged_as_skinned_drops_the_blend_data() {
    let d = parse_after(|m, g| skinned(m, g, 0)).unwrap();
    assert!(d.meshes[0].bone_indices.is_empty() && d.meshes[0].bone_weights.is_empty());
    assert_eq!(d.meshes[0].positions.len(), 3);
}

#[test]
fn the_drawable_has_its_bounds() {
    let d = parse_after(|m, _| {
        for (i, v) in [-1.0f32, -2.0, -3.0].iter().enumerate() {
            putf(m, 0x20 + i * 4, *v);
            putf(m, 0x30 + i * 4, -*v);
        }
    })
    .unwrap();
    assert_eq!((d.bounds_min, d.bounds_max), ([-1.0, -2.0, -3.0], [1.0, 2.0, 3.0]));
}
