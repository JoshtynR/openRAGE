use rage_core::hash::joaat;

use super::support::{close, dictionary, drawable, shader, texture, triangle};
use crate::models::{
    LoadedModel, default_visibility, dictionary_names, is_model, is_ped_dictionary, material_color, ped_group,
    vehicle_shared_names,
};

fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

#[test]
fn model_files_are_recognised_by_extension_in_any_case() {
    for name in ["a.ydr", "A.YFT", "x.ydd", "p.ypt", "c.ybn", "a.wdr", "a.wbd", "a.#dr", "a.#nv", "n.ynd", "n.YNV"] {
        assert!(is_model(name), "{name}");
    }
    for name in ["a.ytd", "a.txt", "ydr", "a.ydr.bak", ""] {
        assert!(!is_model(name), "{name}");
    }
}

#[test]
fn dictionary_drawables_are_named_by_component_hash_or_file() {
    let head = joaat("head_000_r");
    let names = dictionary_names("mp_m", &[head, 0x00ab_cdef, 0]);
    assert_eq!(names, ["head_000_r", "mp_m#00abcdef", "mp_m#2"]);
}

#[test]
fn a_dictionary_of_two_ped_components_is_a_ped() {
    assert!(is_ped_dictionary(&strings(&["head_000_r", "uppr_000_u"])));
    assert!(!is_ped_dictionary(&strings(&["head_000_r", "rock#1"])));
    assert!(!is_ped_dictionary(&[]));
}

#[test]
fn a_ped_shows_the_first_variant_of_every_component() {
    let names = strings(&["uppr_001_u", "head_001_r", "head_000_r", "uppr_000_u", "lowr_000_r"]);
    assert_eq!(default_visibility(&names), [false, false, true, true, true]);
}

#[test]
fn other_dictionaries_show_everything_up_to_a_limit() {
    let names: Vec<String> = (0..70).map(|i| format!("prop#{i}")).collect();
    let shown = default_visibility(&names);
    assert_eq!(shown.iter().filter(|v| **v).count(), 64);
    assert!(shown[63] && !shown[64]);
    assert!(default_visibility(&[]).is_empty());
}

#[test]
fn ped_components_have_readable_groups() {
    assert_eq!(ped_group("uppr_001_u"), "Upper body");
    assert_eq!(ped_group("head_000_r"), "Head");
    assert_eq!(ped_group("jbib_099_m"), "Jacket");
    assert_eq!(ped_group("suse_000_u"), "suse");
    assert_eq!(ped_group("uppr_100_u"), "");
    assert_eq!(ped_group("wheel_lf"), "");
}

#[test]
fn collision_materials_are_coloured_by_what_they_are_made_of() {
    let rgb = |r: f32, g: f32, b: f32| [r / 255.0, g / 255.0, b / 255.0, 1.0];
    assert_eq!(material_color("Grass_short", 0), rgb(110.0, 170.0, 80.0));
    assert_eq!(material_color("WATER", 3), rgb(80.0, 150.0, 220.0));
    assert_eq!(material_color("plywood", 3), rgb(170.0, 120.0, 75.0));
    assert_eq!(material_color("CAR_METAL", 3), rgb(120.0, 140.0, 170.0));
    assert_eq!(material_color("GLASS_BULLETPROOF", 3), rgb(150.0, 210.0, 230.0));
    assert_eq!(material_color("GRAVEL", 3), rgb(190.0, 160.0, 110.0));
    assert_eq!(material_color("BRICK", 3), rgb(175.0, 175.0, 180.0));
    assert_eq!(material_color("LEATHER", 3), rgb(200.0, 130.0, 160.0));
}

#[test]
fn an_unknown_material_gets_a_stable_soft_colour_per_index() {
    let first = material_color("UNKNOWN", 0);
    assert!(first.iter().zip([0.85, 0.45, 0.45, 1.0]).all(|(a, b)| close(*a, b)));
    assert_eq!(material_color("OTHER", 0), first);
    assert_ne!(material_color("UNKNOWN", 1), first);
    for index in 0..=255u8 {
        let c = material_color("?", index);
        assert!(c[..3].iter().all(|v| (0.45..=0.85 + 1e-4).contains(v)) && c[3] == 1.0);
    }
}

fn hands() -> LoadedModel {
    let shaders = |diffuse: &str| vec![shader(1, &[diffuse])];
    let mut model = LoadedModel::from_drawables(vec![
        ("hand_000_r".into(), drawable(shaders("hand_diff_000_a_whi"), vec![triangle(0)])),
        ("hand_001_r".into(), drawable(shaders("hand_diff_001_a_whi"), vec![triangle(0)])),
        ("head_000_r".into(), drawable(shaders("head_diff_000_a_whi"), vec![triangle(0)])),
    ]);
    model.add_textures(
        "hand.ytd".into(),
        dictionary(vec![texture("hand_diff_001_b_whi", 1, 1, &[0; 4]), texture("hand_diff_001_c_whi", 1, 1, &[0; 4])]),
    );
    model
}

#[test]
fn choosing_a_gta4_component_shows_only_that_drawable_of_it() {
    let mut model = hands();
    model.choose_gta4_components(&[("hand", 1, 0)]);
    assert_eq!(model.default_visibility(), [false, true, true]);
}

#[test]
fn choosing_a_texture_variant_renames_the_drawables_diffuse_texture() {
    let mut model = hands();
    model.choose_gta4_components(&[("hand", 1, 1)]);
    let s = &model.drawables[1].1.shaders[0];
    assert_eq!(s.textures, ["hand_diff_001_b_whi"]);
    assert_eq!(s.samplers[0].1, "hand_diff_001_b_whi");
    assert_eq!(model.drawables[0].1.shaders[0].textures, ["hand_diff_000_a_whi"]);
    assert!(model.texture(&model.drawables[1].1, &model.drawables[1].1.shaders[0].textures[0]).is_some());
}

#[test]
fn a_missing_texture_variant_or_component_changes_nothing() {
    let mut model = hands();
    model.choose_gta4_components(&[("hand", 1, 5), ("feet", 0, 0), ("hand", 7, 0)]);
    assert_eq!(model.default_visibility(), [false, true, true]);
    assert_eq!(model.drawables[1].1.shaders[0].textures, ["hand_diff_001_a_whi"]);
    let mut model = hands();
    model.choose_gta4_components(&[("hand", 0, 30)]);
    assert_eq!(model.default_visibility(), [true, false, true]);
}

#[test]
fn vehicles_always_ask_for_vehshare_and_interiors_for_their_own_dictionary() {
    let interior = drawable(vec![shader(1, &["SuperGT_Interior"]), shader(2, &["body"])], Vec::new());
    let drawables = vec![("car".to_owned(), interior)];
    assert_eq!(vehicle_shared_names(&drawables, &[]), ["vehshare.ytd", "vehicles_supergt_interior.ytd"]);
    let external = vec![("vehshare.ytd".to_owned(), dictionary(Vec::new()))];
    assert_eq!(vehicle_shared_names(&drawables, &external), ["vehicles_supergt_interior.ytd"]);
    assert!(vehicle_shared_names(&[], &external).is_empty());
}

#[test]
fn an_interior_dictionary_is_asked_for_once() {
    let a = drawable(vec![shader(1, &["x_interior"])], Vec::new());
    let b = drawable(vec![shader(1, &["X_INTERIOR"])], Vec::new());
    let names = vehicle_shared_names(&[("a".into(), a), ("b".into(), b)], &[]);
    assert_eq!(names, ["vehshare.ytd", "vehicles_x_interior.ytd"]);
}
