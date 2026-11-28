use super::super::*;
use rage_formats::math::IDENTITY;

fn triangle(material: &str, parts: &[&str]) -> ObjMesh {
    ObjMesh {
        material: material.into(),
        positions: vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        normals: vec![[1.0, 0.0, 0.0]; 3],
        indices: vec![0, 1, 2],
        part_names: parts.iter().map(|p| p.to_string()).collect(),
        parts: vec![0; 3],
        ..Default::default()
    }
}

fn info(index: u16, texture: Option<&str>, takes_texture: bool) -> ShaderInfo {
    ShaderInfo { index, texture: texture.map(String::from), takes_texture }
}

fn target(place: Place, names: &[&str], shaders: &[u16]) -> Target {
    Target::new(place, names.iter().map(|s| s.to_string()).collect(), shaders.to_vec())
}

fn no_textures() -> HashMap<String, Texture> {
    HashMap::new()
}

#[test]
fn a_fitter_needs_a_place_with_shaders() {
    let textures = no_textures();
    let err = |targets, shader| Fitter::with_targets(targets, Some(0), shader, &textures).err().unwrap().to_string();
    assert_eq!(err(Vec::new(), None), "the template has no place for meshes");
    assert_eq!(err(vec![target(Place::Main, &[], &[])], None), "Main: the template has no shader meshes can use there");
    assert_eq!(
        err(vec![target(Place::Child(1), &[], &[2]), target(Place::Entry(3), &[], &[])], None),
        "Entry(3): the template has no shader meshes can use there"
    );
    assert_eq!(
        err(vec![target(Place::Main, &[], &[0, 2])], Some(5)),
        "shader 5 cannot be used; the template has [0, 2]"
    );
    assert!(
        Fitter::with_targets(
            vec![target(Place::Main, &[], &[0]), target(Place::Child(0), &[], &[7])],
            Some(0),
            Some(7),
            &textures
        )
        .is_ok()
    );
}

#[test]
fn materials_take_the_shaders_in_order_and_the_last_takes_the_rest() {
    let textures = no_textures();
    let mut fit = Fitter::new(&[4, 6], None, &textures).unwrap();
    let out = fit.level(vec![triangle("a", &[""]), triangle("b", &[""]), triangle("c", &[""])]).swap_remove(0);
    assert_eq!(out.iter().map(|m| m.shader).collect::<Vec<_>>(), [0, 1, 2]);
    let shaders: Vec<u16> = fit.materials().iter().map(|(_, m)| m.shader).collect();
    assert_eq!(shaders, [4, 6, 6]);
}

#[test]
fn the_chosen_shader_takes_every_material_it_can() {
    let textures = no_textures();
    let mut fit = Fitter::new(&[1, 2, 3], Some(2), &textures).unwrap();
    fit.level(vec![triangle("a", &[""]), triangle("b", &[""])]);
    assert!(fit.materials().iter().all(|(_, m)| m.shader == 2));
}

#[test]
fn a_material_named_with_a_shader_number_uses_that_shader() {
    let textures = no_textures();
    let mut fit = Fitter::new(&[1, 2, 3], Some(1), &textures).unwrap();
    fit.level(vec![triangle("#3", &[""]), triangle("#9", &[""]), triangle("#x", &[""])]);
    assert_eq!(fit.materials().iter().map(|(_, m)| m.shader).collect::<Vec<_>>(), [3, 1, 1]);
    assert_eq!(fit.unusable, ["#9"]);
}

#[test]
fn a_material_named_after_a_shaders_texture_goes_on_that_shader() {
    let textures = no_textures();
    let infos = vec![info(1, Some("paint"), true), info(2, Some("plate"), true)];
    let mut fit = Fitter::new(&[1, 2], None, &textures).unwrap().with_shader_info(infos);
    fit.level(vec![triangle("kind_plate", &[""]), triangle("kind_paint", &[""])]);
    assert_eq!(fit.materials().iter().map(|(_, m)| m.shader).collect::<Vec<_>>(), [2, 1]);
}

#[test]
fn a_texture_is_given_to_the_material_unless_the_shader_takes_none() {
    let tex = rage_formats::ydr_write::texture_from_rgba("t", 4, 4, &[200; 64]).unwrap();
    let textures: HashMap<_, _> = [("a".to_string(), tex.clone()), ("b".to_string(), tex)].into();
    let infos = vec![info(1, None, true), info(2, None, false)];
    let mut fit = Fitter::new(&[1, 2], None, &textures).unwrap().with_shader_info(infos);
    fit.level(vec![triangle("a", &[""]), triangle("b", &[""])]);
    let materials = fit.materials();
    assert!(materials[0].1.texture.is_some());
    assert!(materials[1].1.texture.is_none());
    assert_eq!(fit.targets()[0].textures_kept, ["b"]);
}

#[test]
fn a_material_in_two_levels_is_one_material() {
    let textures = no_textures();
    let mut fit = Fitter::new(&[0, 2], None, &textures).unwrap();
    let high = fit.level(vec![triangle("a", &[""]), triangle("c", &[""])]).swap_remove(0);
    let low = fit.level(vec![triangle("c", &[""]), triangle("d", &[""])]).swap_remove(0);
    assert_eq!(high.iter().map(|m| m.shader).collect::<Vec<_>>(), [0, 1]);
    assert_eq!(low.iter().map(|m| m.shader).collect::<Vec<_>>(), [1, 2]);
}

#[test]
fn parts_go_to_the_place_they_are_named_after_or_to_the_default() {
    let textures = no_textures();
    let targets = vec![target(Place::Main, &[], &[0]), target(Place::Child(0), &["wheel_lf"], &[1])];
    let mut fit = Fitter::with_targets(targets, Some(0), None, &textures).unwrap();
    let out = fit.level(vec![triangle("m", &["wheel_lf_3"]), triangle("n", &["roof"])]);
    assert_eq!(out[0].len(), 1);
    assert_eq!(out[1].len(), 1);
    assert_eq!(fit.targets()[0].parts, ["roof"]);
    assert_eq!(fit.targets()[1].parts, ["wheel_lf_3"]);
    assert!(fit.unplaced.is_empty());
}

#[test]
fn parts_without_a_place_and_without_a_default_are_listed_once() {
    let textures = no_textures();
    let mut fit = Fitter::with_targets(vec![target(Place::Entry(0), &["head"], &[0])], None, None, &textures).unwrap();
    let out = fit.level(vec![triangle("m", &["nobody"]), triangle("n", &["nobody"])]);
    assert!(out[0].is_empty());
    assert_eq!(fit.unplaced, ["nobody"]);
}

#[test]
fn a_mesh_with_parts_for_two_places_is_divided() {
    let textures = no_textures();
    let mut mesh = triangle("m", &["body", "wheel_lf"]);
    mesh.positions.extend([[5.0; 3], [6.0; 3], [7.0; 3]]);
    mesh.normals.extend([[0.0, 0.0, 1.0]; 3]);
    mesh.indices.extend([3, 4, 5]);
    mesh.parts = vec![0, 0, 0, 1, 1, 1];
    let targets = vec![target(Place::Main, &[], &[0]), target(Place::Child(0), &["wheel_lf"], &[1])];
    let mut fit = Fitter::with_targets(targets, Some(0), None, &textures).unwrap();
    let out = fit.level(vec![mesh]);
    assert_eq!(out[0][0].positions, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    assert_eq!(out[1][0].positions, [[5.0; 3], [6.0; 3], [7.0; 3]]);
}

#[test]
fn a_place_in_a_bones_space_gets_positions_and_directions_moved() {
    let textures = no_textures();
    let mut at = IDENTITY;
    at[12] = 10.0;
    let place = target(Place::Child(0), &[], &[0]).in_bone_space(&at);
    let mut fit = Fitter::with_targets(vec![place], Some(0), None, &textures).unwrap();
    let out = fit.level(vec![triangle("m", &[""])]).swap_remove(0);
    assert_eq!(out[0].positions[0], [-9.0, 0.0, 0.0]);
    assert_eq!(out[0].normals[0], [1.0, 0.0, 0.0]);
}

#[test]
fn bone_weights_are_taken_from_the_original_for_every_new_vertex() {
    let textures = no_textures();
    let original = rage_formats::drawable::Mesh {
        positions: vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        bone_indices: vec![[1, 0, 0, 0], [2, 0, 0, 0], [3, 0, 0, 0]],
        bone_weights: vec![[1.0, 0.0, 0.0, 0.0]; 3],
        ..Default::default()
    };
    let weights = Weights::from_meshes(&[original]).unwrap();
    let place = target(Place::Main, &[], &[0]).with_weights(weights);
    assert!(place.has_weights() && place.bones().is_none());
    let mut fit = Fitter::with_targets(vec![place], Some(0), None, &textures).unwrap();
    let out = fit.level(vec![triangle("m", &[""])]).swap_remove(0);
    let bones: Vec<u16> = out[0].blend.iter().map(|b| b.bones[0]).collect();
    assert_eq!(bones, [1, 2, 3]);
    assert!(!target(Place::Main, &[], &[0]).has_weights());
}

#[test]
fn a_mesh_made_only_of_left_out_parts_gives_nothing() {
    let textures = no_textures();
    let bones = Bones::new(vec!["chassis".into(), "wheel_lf".into()]).with_own_models(vec!["wheel_lf".into()]);
    let mut fit = Fitter::new(&[0], None, &textures).unwrap().with_bones(bones);
    let out = fit.level(vec![triangle("m", &["wheel_lf_1"])]).swap_remove(0);
    assert!(out.is_empty());
    assert_eq!(fit.bones().unwrap().left_out, ["wheel_lf_1"]);
    assert!(fit.materials().is_empty(), "no material is made for nothing");
}

#[test]
fn the_targets_come_back_with_what_went_into_them() {
    let textures = no_textures();
    let mut fit = Fitter::new(&[0], None, &textures).unwrap();
    fit.level(vec![triangle("m", &["roof"])]);
    let targets = fit.into_targets();
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].parts, ["roof"]);
    assert_eq!(targets[0].materials[0].0, "m");
}

#[test]
fn the_parts_to_write_are_the_places_with_meshes_in_the_closest_level() {
    let textures = no_textures();
    let targets = vec![target(Place::Main, &[], &[0]), target(Place::Child(0), &["wheel"], &[1])];
    let mut fit = Fitter::with_targets(targets, Some(0), None, &textures).unwrap();
    let high = fit.level(vec![triangle("m", &["body"]), triangle("w", &["wheel_1"])]);
    let low = fit.level(vec![triangle("m", &["body"])]);
    let parts = parts_of(&fit, &[high, low]).unwrap();
    assert_eq!(parts.len(), 2);
    assert_eq!((parts[0].0, parts[0].1.len()), (Place::Main, 2));
    assert_eq!((parts[1].0, parts[1].1.len()), (Place::Child(0), 1), "levels up to the first empty one");
    assert_eq!(parts[0].2.len(), 1);
}

#[test]
fn meshes_only_for_a_far_level_are_an_error() {
    let textures = no_textures();
    let targets = vec![target(Place::Main, &[], &[0]), target(Place::Child(0), &["wheel"], &[1])];
    let mut fit = Fitter::with_targets(targets, Some(0), None, &textures).unwrap();
    let high = fit.level(vec![triangle("m", &["body"])]);
    let low = fit.level(vec![triangle("m", &["body"]), triangle("w", &["wheel_1"])]);
    let err = parts_of(&fit, &[high, low]).unwrap_err();
    assert_eq!(err.to_string(), "Child(0): meshes only for further detail levels, none for the closest");
}

#[test]
fn no_meshes_at_all_is_an_error() {
    let textures = no_textures();
    let fit = Fitter::new(&[0], None, &textures).unwrap();
    assert_eq!(parts_of(&fit, &[]).unwrap_err().to_string(), "no meshes for the model: every part was left out");
}

#[test]
fn the_drawable_option_is_only_for_dictionaries() {
    let template = Resource { version: 0, system: Vec::new(), graphics: Vec::new() };
    let err = targets_of(&template, "x64a.rpf/car.ydr", Some("body")).err().unwrap();
    assert_eq!(err.to_string(), "--drawable is for drawable dictionaries (.ydd)");
    assert!(targets_of(&template, "x64a.rpf/car.ydr", None).is_err(), "an empty resource is no model");
    assert!(targets_of(&template, "x64a.rpf/peds.YDD", None).is_err());
}
