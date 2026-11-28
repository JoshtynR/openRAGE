use super::super::{parse, texture_name};
use super::support::*;
use crate::drawable::{Drawable, Shader};

const DIFFUSETEX: u32 = 0xC8E8_C282;
const DIFFUSETEXTURE: u32 = 0x2D14_F172;
const LAYER0: u32 = 0x3463_94EA;
const OTHER: u32 = 0x1234_5678;

const INFO: usize = 0x600;
const LIST: usize = 0x640;
const TEXTURES: usize = 0x680;
const ASSETS: usize = 0x800;

/// One parameter of a shader: its name hash and the word naming what it binds.
struct Param {
    name: u32,
    data: u32,
}

/// A texture a shader binds: its key and the kind word in front of its asset.
struct Bound {
    key: u64,
    kind: u32,
}

fn texture_param(name: u32, number: u32) -> Param {
    Param { name, data: number << 2 }
}

/// The square's resource with its one shader binding `textures` through `params`.
fn with_shader(textures: &[Bound], params: &[Param]) -> Vec<Shader> {
    let (mut s, g) = resource();
    s.resize(0xA00, 0);
    sys_pointer(&mut s, SHADER + 16, LIST);
    sys_pointer(&mut s, SHADER + 32, INFO);
    s[INFO + 1] = textures.len() as u8;
    s[INFO + 4] = params.len() as u8;
    for (i, p) in params.iter().enumerate() {
        put(&mut s, INFO + 8 + i * 8, &p.name.to_le_bytes());
        put(&mut s, INFO + 12 + i * 8, &p.data.to_le_bytes());
    }
    for (i, t) in textures.iter().enumerate() {
        let (texture, asset) = (TEXTURES + i * 80, ASSETS + 16 + i * 32);
        sys_pointer(&mut s, LIST + i * 8, texture);
        sys_pointer(&mut s, texture + 48, asset);
        put(&mut s, asset - 16, &t.kind.to_le_bytes());
        put(&mut s, asset + 8, &t.key.to_le_bytes());
    }
    let drawables: Vec<Drawable> = parse(&s, &g).unwrap();
    drawables.into_iter().next().unwrap().shaders
}

fn texture(key: u64) -> Bound {
    Bound { key, kind: 6 }
}

#[test]
fn a_texture_is_named_by_its_key_in_sixteen_digits() {
    assert_eq!(texture_name(0xAB), "00000000000000ab");
    assert_eq!(texture_name(u64::MAX), "ffffffffffffffff");
}

#[test]
fn a_shader_without_textures_has_only_its_hash() {
    let (s, g) = resource();
    let shaders = parse(&s, &g).unwrap().remove(0).shaders;
    assert_eq!(shaders.len(), 1);
    assert_eq!(shaders[0].name_hash, 0xABCD_1234);
    assert!(shaders[0].textures.is_empty() && shaders[0].samplers.is_empty());
}

#[test]
fn the_base_colour_comes_first_and_the_other_textures_follow() {
    let shaders =
        with_shader(&[texture(0x11), texture(0x22)], &[texture_param(OTHER, 1), texture_param(DIFFUSETEX, 0)]);
    assert_eq!(shaders[0].textures, [texture_name(0x11)]);
    let samplers = &shaders[0].samplers;
    assert_eq!(samplers, &[(crate::drawable::param::DIFFUSE_TEX, texture_name(0x11)), (OTHER, texture_name(0x22))]);
}

#[test]
fn the_best_parameter_for_the_base_colour_wins() {
    let params = [texture_param(LAYER0, 2), texture_param(DIFFUSETEXTURE, 1), texture_param(DIFFUSETEX, 0)];
    let all = [texture(0x11), texture(0x22), texture(0x33)];
    assert_eq!(with_shader(&all, &params)[0].textures, [texture_name(0x11)]);
    assert_eq!(with_shader(&all, &params[..2])[0].textures, [texture_name(0x22)]);
    assert_eq!(with_shader(&all, &params[..1])[0].textures, [texture_name(0x33)]);
}

#[test]
fn the_losing_base_colour_parameters_stay_as_samplers() {
    let params = [texture_param(DIFFUSETEXTURE, 1), texture_param(DIFFUSETEX, 0)];
    let shaders = with_shader(&[texture(0x11), texture(0x22)], &params);
    let samplers: Vec<u32> = shaders[0].samplers.iter().map(|s| s.0).collect();
    assert_eq!(samplers, [crate::drawable::param::DIFFUSE_TEX, DIFFUSETEXTURE]);
}

#[test]
fn only_other_textures_give_no_base_colour() {
    let shaders = with_shader(&[texture(0x22)], &[texture_param(OTHER, 0)]);
    assert!(shaders[0].textures.is_empty());
    assert_eq!(shaders[0].samplers, [(OTHER, texture_name(0x22))]);
}

#[test]
fn parameters_that_are_not_pool_textures_are_skipped() {
    let params = [Param { name: DIFFUSETEX, data: 1 }, texture_param(DIFFUSETEXTURE, 5), texture_param(LAYER0, 0)];
    let shaders = with_shader(&[Bound { key: 0x11, kind: 3 }], &params);
    assert!(shaders[0].textures.is_empty() && shaders[0].samplers.is_empty());
    let shaders = with_shader(&[texture(0)], &[texture_param(DIFFUSETEX, 0)]);
    assert!(shaders[0].textures.is_empty(), "a key of zero names no texture");
}

#[test]
fn a_shader_group_with_no_or_too_many_shaders_lists_none() {
    for count in [0u16, 513] {
        let (mut s, g) = resource();
        put(&mut s, GROUP + 24, &count.to_le_bytes());
        assert!(parse(&s, &g).unwrap()[0].shaders.is_empty(), "{count}");
    }
}

#[test]
fn a_shader_group_that_leads_nowhere_lists_none() {
    let (mut s, g) = resource();
    put(&mut s, GROUP + 16, &[0; 8]);
    assert!(parse(&s, &g).unwrap()[0].shaders.is_empty());
}
