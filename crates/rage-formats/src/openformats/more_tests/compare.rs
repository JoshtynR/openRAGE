use super::super::tests::{files_source, sample};
use super::super::*;
use crate::texture::{Dimension, Format, Texture};

fn pair() -> (OfDrawable, OfDrawable) {
    let d = sample();
    let back = parse_odr(&files_source(&export_odr(&d)), "prop_thing.odr").unwrap();
    (d, back)
}

fn difference_after(edit: impl Fn(&mut OfDrawable)) -> String {
    let (d, mut back) = pair();
    edit(&mut back);
    difference(&d, &back).expect("a difference")
}

#[test]
fn a_drawable_read_back_from_its_text_has_no_difference() {
    let (d, back) = pair();
    assert_eq!(difference(&d, &back), None);
}

#[test]
fn the_number_of_shaders_is_compared_first() {
    assert_eq!(difference_after(|b| drop(b.shaders.pop())), "2 shaders, 1 read back");
}

#[test]
fn a_shader_with_another_name_or_parameter_count_differs() {
    let msg = difference_after(|b| b.shaders[0].name = "other".into());
    assert_eq!(msg, "shader 0: normal_spec with 5 parameters, read back other with 5");
    let msg = difference_after(|b| drop(b.shaders[0].params.pop()));
    assert_eq!(msg, "shader 0: normal_spec with 5 parameters, read back normal_spec with 4");
}

#[test]
fn shader_names_and_texture_names_compare_without_regard_to_case() {
    let (d, mut back) = pair();
    back.shaders[0].name = "NORMAL_SPEC".into();
    back.shaders[0].params[0].1 = OfValue::Texture("PROP_THING_D".into());
    assert_eq!(difference(&d, &back), None);
}

#[test]
fn a_parameter_of_another_kind_or_value_differs() {
    let msg = difference_after(|b| b.shaders[0].params[0].1 = OfValue::Floats(vec![1.0]));
    assert_eq!(
        msg,
        "shader 0: parameter DiffuseSampler = Texture(\"Prop_Thing_D\") read back as DiffuseSampler = Floats([1.0])"
    );
    let msg = difference_after(|b| b.shaders[0].params[2].1 = OfValue::Texture("x".into()));
    assert_eq!(msg, "shader 0: parameter Bumpiness = Floats([1.5]) read back as Bumpiness = Texture(\"x\")");
    let msg = difference_after(|b| b.shaders[0].params[1].0 = "BumpSampler2".into());
    assert!(msg.starts_with("shader 0: parameter BumpSampler = "), "{msg}");
    let msg = difference_after(|b| b.shaders[0].params[3].1 = OfValue::Floats(vec![1.0, 0.0, 0.5]));
    assert!(msg.starts_with("shader 0: parameter SpecMapIntMask"), "{msg}");
}

#[test]
fn a_lost_or_invented_skeleton_differs() {
    assert_eq!(difference_after(|b| b.skeleton = None), "the skeleton is lost");
    let (mut d, back) = pair();
    d.skeleton = None;
    assert_eq!(difference(&d, &back).unwrap(), "the skeleton is lost");
}

#[test]
fn two_drawables_without_skeletons_have_no_skeleton_difference() {
    let mut d = sample();
    d.skeleton = None;
    for m in d.lods.iter_mut().flat_map(|l| &mut l.models) {
        m.bone = 0;
    }
    let back = parse_odr(&files_source(&export_odr(&d)), "prop_thing.odr").unwrap();
    assert!(back.skeleton.is_none());
    assert_eq!(difference(&d, &back), None);
}

#[test]
fn another_bone_count_or_crc_differs() {
    assert_eq!(difference_after(|b| drop(b.skeleton.as_mut().unwrap().bones.pop())), "skeleton: 4 bones, 3 read back");
    assert_eq!(difference_after(|b| b.skeleton.as_mut().unwrap().crc += 1), "skeleton: 4 bones, 4 read back");
}

#[test]
fn a_changed_bone_is_named_by_its_place_in_the_model() {
    let msg = difference_after(|b| b.skeleton.as_mut().unwrap().bones[0].name = "base".into());
    assert_eq!(msg, "bone 0 (root) differs after reading back");
    let msg = difference_after(|b| b.skeleton.as_mut().unwrap().bones[0].translation[1] = 9.0);
    assert_eq!(msg, "bone 0 (root) differs after reading back");
    let msg = difference_after(|b| b.skeleton.as_mut().unwrap().bones[0].tag += 1);
    assert_eq!(msg, "bone 0 (root) differs after reading back");
    let msg = difference_after(|b| b.skeleton.as_mut().unwrap().bones[0].flags = 0);
    assert_eq!(msg, "bone 0 (root) differs after reading back");
    let msg = difference_after(|b| b.skeleton.as_mut().unwrap().bones[0].rotation[0] = 0.5);
    assert_eq!(msg, "bone 0 (root) differs after reading back");
    let msg = difference_after(|b| b.skeleton.as_mut().unwrap().bones[0].scale[2] = 2.0);
    assert_eq!(msg, "bone 0 (root) differs after reading back");
}

#[test]
fn a_bone_that_moved_to_another_parent_differs() {
    let msg = difference_after(|b| b.skeleton.as_mut().unwrap().bones[1].parent = -1);
    assert_eq!(msg, "bone 1 (arm) differs after reading back");
}

#[test]
fn bounds_are_compared() {
    assert_eq!(difference_after(|b| b.center[0] += 1.0), "bounds differ");
    assert_eq!(difference_after(|b| b.radius += 1.0), "bounds differ");
    assert_eq!(difference_after(|b| b.aabb_min[2] -= 1.0), "bounds differ");
    assert_eq!(difference_after(|b| b.aabb_max[0] += 1.0), "bounds differ");
}

#[test]
fn numbers_within_the_written_precision_are_the_same() {
    let (d, mut back) = pair();
    back.radius *= 1.0 + 1e-7;
    back.center[1] += 1e-7;
    assert_eq!(difference(&d, &back), None);
}

#[test]
fn a_level_with_another_number_of_models_differs() {
    assert_eq!(difference_after(|b| drop(b.lods[0].models.pop())), "High: 2 models, 1 read back");
    assert_eq!(difference_after(|b| b.lods[1].distance = 1.0), "Med: 1 models, 1 read back");
    assert_eq!(difference_after(|b| b.lods[3].models.push(OfModel::default())), "Vlow: 0 models, 1 read back");
}

#[test]
fn a_model_with_another_header_differs() {
    let header = "High model 0: header differs after reading back";
    assert_eq!(difference_after(|b| b.lods[0].models[0].bone += 1), header);
    assert_eq!(difference_after(|b| b.lods[0].models[0].skinned = true), header);
    assert_eq!(difference_after(|b| b.lods[0].models[0].bone_count = 4), header);
    assert_eq!(difference_after(|b| b.lods[0].models[0].mask = 1), header);
    assert_eq!(
        difference_after(|b| {
            b.lods[0].models[0].bounds.pop();
        }),
        header
    );
    assert_eq!(difference_after(|b| drop(b.lods[0].models[0].geometries.pop())), header);
}

#[test]
fn a_model_with_other_bounds_differs() {
    assert_eq!(difference_after(|b| b.lods[0].models[0].bounds[1].0[0] += 1.0), "High model 0: bounds differ");
    assert_eq!(difference_after(|b| b.lods[1].models[0].bounds[0].1[2] += 1.0), "Med model 0: bounds differ");
}

#[test]
fn a_geometry_with_another_shader_declaration_or_indices_differs() {
    let what = "High model 0 geometry 1: shader, declaration or indices differ";
    assert_eq!(difference_after(|b| b.lods[0].models[0].geometries[1].shader += 1), what);
    assert_eq!(difference_after(|b| b.lods[0].models[0].geometries[1].decl.flags ^= 0x4000), what);
    assert_eq!(difference_after(|b| b.lods[0].models[0].geometries[1].indices[0] = 2), what);
}

#[test]
fn a_changed_vertex_component_is_named() {
    let msg = difference_after(|b| b.lods[0].models[1].geometries[0].attributes[1].1[0][0] += 0.5);
    assert_eq!(msg, "High model 1 geometry 0: vertex component 1 differs after reading back");
    let msg = difference_after(|b| {
        b.lods[1].models[0].geometries[0].attributes[0].1.pop();
    });
    assert_eq!(msg, "Med model 0 geometry 0: vertex component 0 differs after reading back");
}

#[test]
fn values_beyond_a_components_width_are_not_compared() {
    let (d, mut back) = pair();
    let g = &mut back.lods[0].models[0].geometries[0];
    g.attributes[0].1[0][3] = 77.0;
    assert_eq!(difference(&d, &back), None);
}

#[test]
fn the_number_of_embedded_textures_is_compared() {
    assert_eq!(difference_after(|b| drop(b.textures.pop())), "1 embedded textures, 0 read back");
}

#[test]
fn an_embedded_texture_that_differs_is_named() {
    let msg = difference_after(|b| b.textures[0].texture.data[0] ^= 1);
    assert_eq!(msg, "texture Prop_Thing_D differs after reading back: pixels differ, first at byte 0 of 8");
}

fn texture() -> Texture {
    Texture {
        name: "Prop_D".into(),
        width: 8,
        height: 4,
        depth: 1,
        levels: 1,
        format: Format::BC1_UNORM,
        dimension: Dimension::Texture2D,
        usage: 20,
        data: vec![1; 16],
    }
}

fn texture_message(edit: impl Fn(&mut Texture)) -> String {
    let a = texture();
    let mut b = texture();
    edit(&mut b);
    texture_difference(&a, &b).expect("a difference")
}

#[test]
fn equal_textures_have_no_difference_and_names_ignore_case() {
    let a = texture();
    assert_eq!(texture_difference(&a, &a.clone()), None);
    let b = Texture { name: "prop_d".into(), ..a.clone() };
    assert_eq!(texture_difference(&a, &b), None);
}

#[test]
fn each_kind_of_texture_difference_has_its_message() {
    let head = "texture Prop_D differs after reading back: ";
    assert_eq!(texture_message(|t| t.name = "other".into()), format!("{head}named other"));
    assert_eq!(texture_message(|t| t.width = 16), format!("{head}16×4×1 with 1 levels"));
    assert_eq!(texture_message(|t| t.height = 2), format!("{head}8×2×1 with 1 levels"));
    assert_eq!(texture_message(|t| t.depth = 6), format!("{head}8×4×6 with 1 levels"));
    assert_eq!(texture_message(|t| t.levels = 2), format!("{head}8×4×1 with 2 levels"));
    assert_eq!(texture_message(|t| t.format = Format::BC3_UNORM), format!("{head}format BC3 instead of BC1"));
    assert_eq!(texture_message(|t| t.dimension = Dimension::Cube), format!("{head}Cube instead of Texture2D"));
    assert_eq!(texture_message(|t| t.usage = 22), format!("{head}usage 22 instead of 20"));
    assert_eq!(texture_message(|t| t.data = vec![1; 15]), format!("{head}15 bytes of pixels instead of 16"));
    assert_eq!(texture_message(|t| t.data[5] = 2), format!("{head}pixels differ, first at byte 5 of 16"));
}
