use rage_core::hash::joaat;
use rage_formats::math::{self, Mat4};
use serde_json::Value;

use super::support::{dictionary, drawable, shader, texture, triangle};
use crate::models::{LoadedModel, MaterialLook, scene_to_glb, to_glb};

fn json_of(glb: &[u8]) -> Value {
    assert_eq!(&glb[..4], b"glTF");
    assert_eq!(u32::from_le_bytes(glb[4..8].try_into().unwrap()), 2);
    assert_eq!(u32::from_le_bytes(glb[8..12].try_into().unwrap()) as usize, glb.len());
    let len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    assert_eq!(&glb[16..20], b"JSON");
    serde_json::from_slice(&glb[20..20 + len]).unwrap()
}

fn model() -> LoadedModel {
    let mut d = drawable(
        vec![shader(joaat("glass"), &["lens"]), shader(joaat("vehicle_paint1"), &[])],
        vec![triangle(0), triangle(1)],
    );
    d.textures = Some(dictionary(vec![texture("lens", 1, 1, &[255, 0, 0, 255])]));
    let mut model = LoadedModel::from_drawables(vec![("body".into(), d)]);
    let mut moved = model.parts[0].clone();
    moved.name = "second".into();
    moved.transform = math::from_trs([5.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]);
    model.parts.push(moved);
    model
}

fn names(json: &Value) -> Vec<&str> {
    json["nodes"].as_array().unwrap().iter().map(|n| n["name"].as_str().unwrap()).collect()
}

#[test]
fn a_model_with_every_part_hidden_has_no_glb() {
    let model = model();
    let mut look = model.default_look();
    look.parts = vec![false, false];
    assert!(to_glb(&model, "x", &look).is_none());
}

#[test]
fn the_glb_has_one_node_per_shown_part_under_a_named_root() {
    let model = model();
    let mut look = model.default_look();
    let glb = to_glb(&model, "My car", &look).unwrap();
    let json = json_of(&glb);
    assert_eq!(names(&json), ["My car", "body", "second"]);
    assert_eq!(json["meshes"].as_array().unwrap().len(), 1);
    assert_eq!(json["nodes"][2]["matrix"][12], 5.0);
    look.parts[0] = false;
    let json = json_of(&to_glb(&model, "My car", &look).unwrap());
    assert_eq!(names(&json), ["My car", "second"]);
}

#[test]
fn textures_are_embedded_as_png_and_tints_become_base_colour_factors() {
    let model = model();
    let mut look = model.default_look();
    look.materials[1] = MaterialLook { visible: true, tint: [0.5, 0.25, 0.0, 1.0] };
    let json = json_of(&to_glb(&model, "x", &look).unwrap());
    assert_eq!(json["images"][0]["mimeType"], "image/png");
    let materials = json["materials"].as_array().unwrap();
    assert_eq!(materials[0]["name"], "lens");
    assert_eq!(materials[0]["pbrMetallicRoughness"]["baseColorTexture"]["index"], 0);
    assert!(materials[0]["pbrMetallicRoughness"].get("baseColorFactor").is_none());
    let factor: Vec<f64> = materials[1]["pbrMetallicRoughness"]["baseColorFactor"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    assert_eq!(factor, [0.5, 0.25, 0.0, 1.0]);
}

#[test]
fn a_hidden_material_leaves_its_meshes_out() {
    let model = model();
    let mut look = model.default_look();
    let both = json_of(&to_glb(&model, "x", &look).unwrap());
    assert_eq!(both["meshes"][0]["primitives"].as_array().unwrap().len(), 2);
    look.materials[1].visible = false;
    let json = json_of(&to_glb(&model, "x", &look).unwrap());
    assert_eq!(json["meshes"][0]["primitives"].as_array().unwrap().len(), 1);
}

fn at(x: f32) -> Mat4 {
    math::from_trs([x, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3])
}

#[test]
fn a_scene_without_placements_has_no_glb() {
    let model = model();
    let look = model.default_look();
    assert!(scene_to_glb("map", &[], [0.0; 3]).is_none());
    assert!(scene_to_glb("map", &[(&model, &look, &[])], [0.0; 3]).is_none());
    let hidden = crate::models::Look { parts: vec![false, false], materials: look.materials.clone() };
    assert!(scene_to_glb("map", &[(&model, &hidden, &[at(0.0)])], [0.0; 3]).is_none());
}

#[test]
fn a_scene_places_every_shown_part_at_every_placement_around_the_centre() {
    let (a, b) = (model(), model());
    let (look_a, look_b) = (a.default_look(), b.default_look());
    let (first, second) = ([at(10.0), at(20.0)], [at(30.0)]);
    let items: [(&LoadedModel, &crate::models::Look, &[Mat4]); 2] = [(&a, &look_a, &first), (&b, &look_b, &second)];
    let json = json_of(&scene_to_glb("map", &items, [10.0, 0.0, 0.0]).unwrap());
    assert_eq!(names(&json).len(), 1 + 2 * 2 + 2);
    assert_eq!(json["meshes"].as_array().unwrap().len(), 2);
    let xs: Vec<f64> =
        json["nodes"].as_array().unwrap()[1..].iter().map(|n| n["matrix"][12].as_f64().unwrap()).collect();
    assert_eq!(xs, [0.0, 5.0, 10.0, 15.0, 20.0, 25.0]);
    let meshes: Vec<u64> = json["nodes"].as_array().unwrap()[1..].iter().map(|n| n["mesh"].as_u64().unwrap()).collect();
    assert_eq!(meshes, [0, 0, 0, 0, 1, 1]);
}
