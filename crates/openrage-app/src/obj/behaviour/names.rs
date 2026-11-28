use super::super::*;

fn info(index: u16, texture: Option<&str>, takes_texture: bool) -> ShaderInfo {
    ShaderInfo { index, texture: texture.map(String::from), takes_texture }
}

#[test]
fn what_tools_add_to_a_part_name_is_taken_off() {
    assert_eq!(name_candidates("Door_DSide_F.001"), ("door_dside_f".into(), None));
    assert_eq!(name_candidates("  wheel_lf_lod2 "), ("wheel_lf".into(), None));
    assert_eq!(name_candidates("wheel_lf_lod9"), ("wheel_lf_lod9".into(), None));
    assert_eq!(name_candidates("door_dside_f_3"), ("door_dside_f_3".into(), Some("door_dside_f".into())));
    assert_eq!(name_candidates("extra_1.002"), ("extra_1".into(), Some("extra".into())));
    assert_eq!(name_candidates("trailing_"), ("trailing_".into(), None));
    assert_eq!(name_candidates("plain"), ("plain".into(), None));
}

#[test]
fn a_part_finds_the_name_it_is_called_after() {
    let names = ["chassis", "Door_DSide_F", "extra_1", "extra"];
    assert_eq!(find_name(&names, "door_dside_f.001"), Some(1));
    assert_eq!(find_name(&names, "DOOR_DSIDE_F_4"), Some(1));
    assert_eq!(find_name(&names, "extra_1"), Some(2), "a name that keeps its number first");
    assert_eq!(find_name(&names, "extra_7"), Some(3));
    assert_eq!(find_name(&names, "bonnet"), None);
}

#[test]
fn names_with_other_characters_match_the_way_the_export_writes_them() {
    let names = ["ped#1a2b", "arm-left"];
    assert_eq!(find_name(&names, "ped_1a2b_3"), Some(0));
    assert_eq!(find_name(&names, "ARM-LEFT"), Some(1));
}

#[test]
fn texture_names_are_lowercase_with_underscores() {
    assert_eq!(texture_name("Vehicle Paint #1"), "vehicle_paint__1");
    assert_eq!(texture_name("AbC123"), "abc123");
    assert_eq!(texture_name(""), "texture");
    assert_eq!(texture_name(&"x".repeat(100)).len(), 60);
}

#[test]
fn a_material_is_matched_to_the_shader_of_its_texture() {
    let infos = [info(0, Some("paint"), false), info(4, Some("Plate01"), true), info(5, None, true)];
    assert_eq!(shader_named(&infos, "plate01", None), Some(4));
    assert_eq!(shader_named(&infos, "Plate_Shader_PLATE01", None), Some(4));
    assert_eq!(shader_named(&infos, "other", Some("PLATE01")), Some(4));
    assert_eq!(shader_named(&infos, "paint", None), Some(0));
    assert_eq!(shader_named(&infos, "xplate01", None), None, "only an underscore may come before the texture name");
    assert_eq!(shader_named(&infos, "glass", Some("glass")), None);
    assert_eq!(shader_named(&[], "paint", None), None);
}

#[test]
fn textures_stay_only_where_the_shader_takes_one() {
    let infos = [info(0, None, false), info(1, None, true)];
    let tex = || rage_formats::ydr_write::texture_from_rgba("t", 4, 4, &[9; 64]).unwrap();
    let (kept, dropped) = fit_texture(&infos, 0, Some(tex()));
    assert!(kept.is_none() && dropped);
    let (kept, dropped) = fit_texture(&infos, 1, Some(tex()));
    assert!(kept.is_some() && !dropped);
    let (kept, dropped) = fit_texture(&infos, 9, Some(tex()));
    assert!(kept.is_some() && !dropped, "a shader nobody knows takes one");
    let (kept, dropped) = fit_texture(&infos, 0, None);
    assert!(kept.is_none() && !dropped);
}
