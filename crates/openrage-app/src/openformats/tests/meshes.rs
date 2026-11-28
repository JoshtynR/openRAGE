use super::super::*;
use super::support::*;

fn ctx<'a>(
    skinned: bool,
    world: &'a [math::Mat4],
    map: &'a [u16],
    bones: &'a dyn Fn(usize) -> Option<usize>,
) -> MeshCtx<'a> {
    MeshCtx { skinned_template: skinned, world, shader_map: map, bone_map: bones }
}

fn translated(x: f32) -> math::Mat4 {
    let mut m = math::IDENTITY;
    m[12] = x;
    m
}

#[test]
fn a_geometry_becomes_a_mesh_on_the_templates_shader() {
    let extra = vec![
        (component::NORMAL, vec![[0.0, 0.0, 1.0, 0.0]; 3]),
        (component::COLOUR0, vec![[255.0, 0.0, 51.0, 255.0]; 3]),
        (component::TEXCOORD0, vec![[0.25, 0.75, 0.0, 0.0]; 3]),
    ];
    let g = geometry(2, &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], extra);
    let bones = |i| Some(i);
    let mesh = geometry_mesh(&ctx(false, &[], &[5, 6, 7], &bones), &g, 0, None).unwrap();
    assert_eq!(mesh.shader, 7);
    assert_eq!(mesh.positions, [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    assert_eq!(mesh.normals, [[0.0, 0.0, 1.0]; 3]);
    assert_eq!(mesh.uvs, [[0.25, 0.75]; 3]);
    assert_eq!(mesh.colors, [[1.0, 0.0, 51.0 / 255.0, 1.0]; 3]);
    assert_eq!(mesh.indices, [0, 1, 2]);
    assert!(mesh.bones.is_empty() && mesh.blend.is_empty());
}

#[test]
fn a_geometry_with_only_positions_gets_no_other_attributes() {
    let bones = |i| Some(i);
    let mesh = geometry_mesh(&ctx(false, &[], &[0], &bones), &triangle(0), 0, None).unwrap();
    assert!(mesh.normals.is_empty() && mesh.uvs.is_empty() && mesh.colors.is_empty());
}

#[test]
fn a_geometry_of_a_shader_the_files_lack_is_an_error() {
    let bones = |i| Some(i);
    let err = geometry_mesh(&ctx(false, &[], &[0], &bones), &triangle(3), 0, None).unwrap_err();
    assert_eq!(err.to_string(), "a geometry uses shader 3, which the files do not have");
}

#[test]
fn a_fixed_models_vertices_move_into_the_target_bones_space() {
    let mut g = triangle(0);
    g.attributes.push((component::NORMAL, vec![[1.0, 0.0, 0.0, 0.0]; 3]));
    let bones = |i| Some(i);
    let to_target = translated(10.0);
    let mesh = geometry_mesh(&ctx(false, &[], &[0], &bones), &g, 1, Some(&to_target)).unwrap();
    assert_eq!(mesh.positions[1], [11.0, 0.0, 0.0]);
    assert_eq!(mesh.normals[0], [1.0, 0.0, 0.0], "directions are not translated");
}

#[test]
fn the_space_of_bone_zero_is_the_model_space() {
    let world = [translated(100.0), translated(3.0), translated(5.0)];
    let to = |bone, target| bone_to_target(&world, bone, target);
    assert_eq!(to(1, 0).unwrap()[12], 3.0);
    assert_eq!(to(0, 2).unwrap()[12], -5.0);
    assert_eq!(to(1, 2).unwrap()[12], -2.0);
    assert!(to(9, 0).is_none());
    assert!(to(0, 9).is_none());
}

#[test]
fn skinned_meshes_move_with_the_bone_of_their_strongest_weight() {
    let idx = vec![[1.0, 2.0, 0.0, 0.0], [1.0, 2.0, 0.0, 0.0]];
    let weights = vec![[0.25, 0.75, 0.0, 0.0], [0.6, 0.4, 0.0, 0.0]];
    let g = geometry(
        0,
        &[[0.0; 3], [1.0, 0.0, 0.0]],
        vec![(component::BLEND_INDICES, idx), (component::BLEND_WEIGHTS, weights)],
    );
    let to_game = |i: usize| Some(i + 10);
    let mut mesh = NewMesh { positions: vec![[0.0; 3]; 2], ..NewMesh::default() };
    skin_mesh(&to_game, &g, 0, &mut mesh).unwrap();
    assert_eq!(mesh.bones, [12, 11]);
    assert_eq!(mesh.blend.len(), 2);
    assert_eq!(mesh.blend[0].bones, [11, 12, 0, 0]);
    assert_eq!(mesh.blend[0].weights, [0.25, 0.75, 0.0, 0.0]);
}

#[test]
fn without_blend_attributes_every_vertex_moves_with_the_models_bone() {
    let mut mesh = NewMesh { positions: vec![[0.0; 3]; 3], ..NewMesh::default() };
    skin_mesh(&|i| Some(i), &triangle(0), 5, &mut mesh).unwrap();
    assert_eq!(mesh.bones, [5, 5, 5]);
    assert!(mesh.blend.is_empty());
}

#[test]
fn a_vertex_on_a_bone_the_game_file_lacks_is_an_error() {
    let g = geometry(
        0,
        &[[0.0; 3]],
        vec![
            (component::BLEND_INDICES, vec![[42.0, 0.0, 0.0, 0.0]]),
            (component::BLEND_WEIGHTS, vec![[1.0, 0.0, 0.0, 0.0]]),
        ],
    );
    let err = skin_mesh(&no_bones, &g, 0, &mut NewMesh::default()).unwrap_err();
    assert_eq!(err.to_string(), "a vertex moves with bone 42, which the game file's skeleton does not have");
}

#[test]
fn a_skinned_template_gets_its_geometries_skinned() {
    let g = geometry(
        0,
        &[[0.0; 3]],
        vec![
            (component::BLEND_INDICES, vec![[3.0, 0.0, 0.0, 0.0]]),
            (component::BLEND_WEIGHTS, vec![[1.0, 0.0, 0.0, 0.0]]),
        ],
    );
    let bones = |i| Some(i * 2);
    let mesh = geometry_mesh(&ctx(true, &[], &[0], &bones), &g, 0, None).unwrap();
    assert_eq!(mesh.bones, [6]);
    assert_eq!(mesh.blend[0].bones[0], 6);
}

#[test]
fn blend_weights_are_normalised_and_unused_bones_dropped() {
    let b = vertex_blend(&|i| Some(i + 1), &[2.0, 3.0, 9.0, 0.0], &[0.2, 0.2, 0.0, 0.0]);
    assert_eq!(b.bones, [3, 4, 0, 0]);
    assert_eq!(b.weights, [0.5, 0.5, 0.0, 0.0]);
}

#[test]
fn blend_with_unmappable_bones_falls_back_to_bone_zero_and_all_zero_weights_stay_zero() {
    let b = vertex_blend(&no_bones, &[5.0, 6.0, 0.0, 0.0], &[1.0, 3.0, 0.0, 0.0]);
    assert_eq!(b.bones, [0, 0, 0, 0]);
    assert_eq!(b.weights, [0.25, 0.75, 0.0, 0.0]);
    let none = vertex_blend(&|i| Some(i), &[1.0; 4], &[0.0; 4]);
    assert_eq!((none.bones, none.weights), ([0; 4], [0.0; 4]));
}

#[test]
fn a_level_has_the_meshes_of_all_its_models_with_their_shaders_mapped() {
    let mut tpl = drawable_with(Vec::new(), None);
    tpl.lods[0] = lod(0, vec![triangle(0)]);
    let mut level = lod(0, vec![triangle(0), triangle(1)]);
    level.models.push(lod(0, vec![triangle(1)]).models.remove(0));
    let bones = |i| Some(i);
    let meshes = lod_meshes(&ctx(false, &[], &[4, 2], &bones), &tpl, 0, &level).unwrap();
    assert_eq!(meshes.iter().map(|m| m.shader).collect::<Vec<_>>(), [4, 2, 2]);
}

#[test]
fn a_level_without_a_template_level_is_matched_to_the_first_one() {
    let mut tpl = drawable_with(Vec::new(), None);
    tpl.lods[0] = lod(0, vec![triangle(0)]);
    let bones = |i| Some(i);
    let level = lod(0, vec![triangle(0)]);
    assert_eq!(lod_meshes(&ctx(false, &[], &[0], &bones), &tpl, 2, &level).unwrap().len(), 1);
}

#[test]
fn a_model_on_a_bone_the_game_file_lacks_is_an_error() {
    let mut tpl = drawable_with(Vec::new(), None);
    tpl.lods[0] = lod(0, vec![triangle(0)]);
    let level = lod(9, vec![triangle(0)]);
    let err = lod_meshes(&ctx(false, &[], &[0], &no_bones), &tpl, 0, &level).unwrap_err();
    assert_eq!(err.to_string(), "model on bone 9, which the game file's skeleton does not have");
}

#[test]
fn a_fixed_model_on_another_bone_is_moved_into_the_target_bones_space() {
    let mut tpl = drawable_with(Vec::new(), None);
    tpl.lods[0] = lod(0, vec![triangle(0)]);
    let world = [math::IDENTITY, translated(2.0)];
    let bones = |i| Some(i);
    let level = lod(1, vec![triangle(0)]);
    let meshes = lod_meshes(&ctx(false, &world, &[0], &bones), &tpl, 0, &level).unwrap();
    assert_eq!(meshes[0].positions[0], [2.0, 0.0, 0.0]);
    let skinned = lod_meshes(&ctx(true, &world, &[0], &bones), &tpl, 0, &level).unwrap();
    assert_eq!(skinned[0].positions[0], [0.0, 0.0, 0.0], "skinned models stay where they are");
}
