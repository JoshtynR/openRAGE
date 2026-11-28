use super::super::*;
use super::support::*;

#[test]
fn a_shader_is_a_vehicle_palette_shader_only_for_vehicles() {
    let s = vehicle_shader();
    assert!(matches!(kind(&s, true), Some(Kind::Vehicle { palette }) if palette == "vpal"));
    assert!(kind(&s, false).is_none(), "the vehicle palette is not a tint palette");
}

#[test]
fn a_shader_with_a_tint_palette_gets_tinted_unless_it_is_the_debug_palette() {
    let tinted = shader(&[(param::LYR0_DIFFUSE_TEX, "shade"), (param::TINT_PALETTE_TEX, "cloth_pal")]);
    assert!(matches!(kind(&tinted, false), Some(Kind::Tint { palette }) if palette == "cloth_pal"));
    assert!(matches!(kind(&tinted, true), Some(Kind::Tint { .. })), "vehicles may have these too");
    let debug = shader(&[(param::LYR0_DIFFUSE_TEX, "shade"), (param::TINT_PALETTE_TEX, "Generic_Skinned_Pal")]);
    assert!(kind(&debug, false).is_none());
}

#[test]
fn a_shader_needs_the_shade_texture_and_a_palette() {
    assert!(kind(&shader(&[(param::TINT_PALETTE_TEX, "p")]), false).is_none());
    assert!(kind(&shader(&[(param::LYR0_DIFFUSE_TEX, "shade")]), true).is_none());
    assert!(kind(&shader(&[]), true).is_none());
}

#[test]
fn a_vehicle_shader_with_a_tint_palette_too_prefers_the_vehicle_palette() {
    let both = shader(&[
        (param::LYR0_DIFFUSE_TEX, "shade"),
        (param::VEH_TINT_PALETTE_TEX, "vpal"),
        (param::TINT_PALETTE_TEX, "tpal"),
    ]);
    assert!(matches!(kind(&both, true), Some(Kind::Vehicle { .. })));
    assert!(matches!(kind(&both, false), Some(Kind::Tint { palette }) if palette == "tpal"));
}

#[test]
fn the_slot_is_the_blue_of_the_vertex_colour_as_a_byte() {
    let mesh = Mesh {
        colors: vec![
            [0.0, 0.0, 0.0, 1.0],
            slot_colour(5),
            [0.0, 0.0, 2.0, 1.0],
            [0.0, 0.0, -1.0, 1.0],
            [0.0, 0.0, 0.5, 1.0],
        ],
        ..Default::default()
    };
    let slots: Vec<u8> = (0..5).map(|v| slot_of(&mesh, v)).collect();
    assert_eq!(slots, [0, 5, 255, 0, 128]);
    assert_eq!(slot_of(&mesh, 99), 0, "a vertex without a colour is in slot 0");
}

#[test]
fn a_submesh_keeps_only_the_vertices_its_triangles_use_in_their_order() {
    let mesh = Mesh {
        shader: 4,
        bone_tags: vec![7],
        positions: (0..5).map(|i| [i as f32, 0.0, 0.0]).collect(),
        normals: (0..5).map(|i| [0.0, i as f32, 0.0]).collect(),
        uvs: (0..5).map(|i| [i as f32, 1.0]).collect(),
        uvs1: (0..5).map(|i| [i as f32, 2.0]).collect(),
        colors: (0..5).map(|i| [i as f32; 4]).collect(),
        bone_indices: (0..5).map(|i| [i as u16, 0, 0, 0]).collect(),
        bone_weights: vec![[1.0, 0.0, 0.0, 0.0]; 5],
        indices: vec![0, 1, 2, 2, 3, 4],
        ..Default::default()
    };
    let sub = submesh(&mesh, &[4, 2, 3, 3, 2, 4]);
    assert_eq!(sub.indices, [0, 1, 2, 2, 1, 0]);
    assert_eq!(sub.positions, [[4.0, 0.0, 0.0], [2.0, 0.0, 0.0], [3.0, 0.0, 0.0]]);
    assert_eq!(sub.normals[2], [0.0, 3.0, 0.0]);
    assert_eq!(sub.uvs[0], [4.0, 1.0]);
    assert_eq!(sub.uvs1[1], [2.0, 2.0]);
    assert_eq!(sub.colors[2], [3.0; 4]);
    assert_eq!(sub.bone_indices[0], [4, 0, 0, 0]);
    assert_eq!(sub.bone_weights.len(), 3);
    assert_eq!((sub.shader, sub.bone_tags), (4, vec![7]));
}

#[test]
fn an_attribute_that_does_not_cover_every_vertex_is_left_out_of_a_submesh() {
    let mesh = Mesh {
        positions: vec![[0.0; 3]; 3],
        uvs: vec![[0.0; 2]; 2],
        colors: vec![[0.0; 4]; 3],
        indices: vec![0, 1, 2],
        ..Default::default()
    };
    let sub = submesh(&mesh, &[0, 1, 2]);
    assert!(sub.uvs.is_empty() && sub.normals.is_empty());
    assert_eq!((sub.positions.len(), sub.colors.len()), (3, 3));
}

fn used(d: &Drawable) -> Vec<u16> {
    d.meshes.iter().map(|m| m.shader).collect()
}

#[test]
fn replaced_shaders_go_and_the_meshes_follow_the_new_numbers() {
    let plain = shader(&[(param::DIFFUSE_TEX, "plain")]);
    let mut d = Drawable {
        shaders: vec![plain.clone(), vehicle_shader(), plain.clone(), vehicle_shader()],
        meshes: vec![Mesh { shader: 2, ..Default::default() }, Mesh { shader: 3, ..Default::default() }],
        ..Default::default()
    };
    let kinds = vec![None, kind(&vehicle_shader(), true), None, kind(&vehicle_shader(), true)];
    drop_replaced(&mut d, &kinds);
    assert_eq!(d.shaders.len(), 3, "the unused palette shader 1 is gone");
    assert_eq!(used(&d), [1, 2]);
}

#[test]
fn when_nothing_is_replaced_nothing_changes() {
    let mut d = Drawable { shaders: vec![vehicle_shader()], meshes: vec![Mesh::default()], ..Default::default() };
    drop_replaced(&mut d, &[kind(&vehicle_shader(), true)]);
    assert_eq!((d.shaders.len(), used(&d)), (1, vec![0]));
}
