use super::super::*;
use super::support::*;

#[test]
fn texture_parameters_give_stripped_names_and_samplers() {
    let d = parse_after(|_, _| {}).unwrap();
    assert_eq!(d.shaders[0].name_hash, 0x1234);
    assert_eq!(d.shaders[0].textures, ["Brick"]);
    assert_eq!(d.shaders[0].samplers, [(0xAABB, "Brick".to_string())]);
}

#[test]
fn parameters_that_are_not_textures_are_skipped() {
    let d = parse_after(|m, _| m[0x1A8] = 1).unwrap();
    assert!(d.shaders[0].textures.is_empty() && d.shaders[0].samplers.is_empty());
}

#[test]
fn parameters_without_a_usable_texture_name_are_skipped() {
    for edit in [
        (|m: &mut Vec<u8>| put(m, 0x1A0, 0)) as fn(&mut Vec<u8>),
        |m| put(m, 0x1C0 + 0x14, 0),
        |m| m[0x1E0] = 0,
        |m| m[0x1E2] = 0x01,
        |m| put(m, 0x1C0 + 0x14, S + 0x3000),
    ] {
        let d = parse_after(|m, _| edit(m)).unwrap();
        assert!(d.shaders[0].textures.is_empty());
    }
}

#[test]
fn two_parameters_naming_one_texture_list_it_once() {
    let d = parse_after(|m, _| {
        put(m, 0x1A4, S + 0x1C0);
        put(m, 0x1B4, 0xCCDD);
        put(m, 0x140 + 0x1C, 2);
    })
    .unwrap();
    assert_eq!(d.shaders[0].textures, ["Brick"]);
    assert_eq!(d.shaders[0].samplers.len(), 2);
}

#[test]
fn a_shader_that_cannot_be_read_costs_the_shader_list() {
    let d = parse_after(|m, _| put(m, 0x120, S + 0x5000)).unwrap();
    assert!(d.shaders.is_empty());
}

#[test]
fn the_shader_name_is_read_when_it_looks_like_one() {
    let (m, g) = base();
    let res = resource(m, g);
    assert_eq!(shader_name(&res, 0x5000_0140).as_deref(), Some("gta_default"));
    assert_eq!(shader_name(&res, 0x5000_0000), None);
    assert_eq!(shader_name(&res, 0x1234), None);
}

#[test]
fn embedded_textures_list_the_structures_in_use() {
    let (mut m, g) = base();
    put(&mut m, 0x104, S + 0x800);
    let res = resource(m, g);
    let found = embedded_textures(&res, Resource::ROOT).unwrap();
    assert_eq!(found.root, 0x5000_0800);
    assert_eq!(found.in_use, [(0x5000_01C0, "gta_default".to_string())]);
}

#[test]
fn a_shader_without_a_name_is_listed_by_its_hash() {
    let (mut m, g) = base();
    put(&mut m, 0x104, S + 0x800);
    put(&mut m, 0x140 + 0x44, 0);
    let found = embedded_textures(&resource(m, g), Resource::ROOT).unwrap();
    assert_eq!(found.in_use[0].1, "00001234");
}

#[test]
fn a_drawable_without_a_dictionary_has_no_embedded_textures() {
    let (m, g) = base();
    assert!(embedded_textures(&resource(m.clone(), g.clone()), Resource::ROOT).is_none());
    let mut none = m;
    put(&mut none, 0x08, 0);
    assert!(embedded_textures(&resource(none, g), Resource::ROOT).is_none());
}

#[test]
fn an_embedded_dictionary_is_read_with_the_drawable() {
    let (mut m, mut g) = base();
    put(&mut m, 0x104, S + 0x800);
    put(&mut m, 0x800 + 0x18, S + 0x840);
    put16(&mut m, 0x800 + 0x1C, 1);
    put(&mut m, 0x840, S + 0x880);
    let t = 0x880;
    put(&mut m, t + 0x14, S + 0x8E0);
    put16(&mut m, t + 0x1C, 4);
    put16(&mut m, t + 0x1E, 4);
    put(&mut m, t + 0x20, 0x3154_5844);
    m[t + 0x27] = 1;
    put(&mut m, t + 0x48, G + 0x100);
    text(&mut m, 0x8E0, "pack:/stone.dds");
    g.resize(0x120, 0);
    g[0x100..0x108].fill(0x5A);
    let d = parse_wdr(&resource(m, g)).unwrap();
    let txd = d.textures.unwrap();
    assert_eq!((txd.textures[0].name.as_str(), txd.textures[0].data.len()), ("stone", 8));
}
