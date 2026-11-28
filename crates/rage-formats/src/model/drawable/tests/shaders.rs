use super::support::{Mem, SYS, group, sga_shader};
use super::*;

fn texture(m: &mut Mem, name: &str) -> u64 {
    let t = m.alloc(0x40);
    let s = m.string(name);
    m.ptr(t + 0x28, s);
    t
}

#[test]
fn enhanced_shaders_name_their_textures_by_slot() {
    let mut m = Mem::new();
    let (a, b) = (texture(&mut m, "diffuse_a"), texture(&mut m, "normal_b"));
    let s = sga_shader(&mut m, 0x1234, &[a, b], 2, &[(param::DIFFUSE_TEX, 0), (param::BUMP_TEX, 4)]);
    let g = group(&mut m, &[s]);
    m.ptr(SYS + 0x10, g);
    let d = parse_ydr(&m.res(159)).unwrap();
    assert_eq!(d.shaders.len(), 1);
    let s = &d.shaders[0];
    assert_eq!(s.name_hash, 0x1234);
    assert_eq!(s.textures, ["diffuse_a", "normal_b"]);
    assert_eq!(s.samplers, [(param::DIFFUSE_TEX, "diffuse_a".to_string()), (param::BUMP_TEX, "normal_b".to_string())]);
    assert_eq!(s.sampler(param::BUMP_TEX), Some("normal_b"));
    assert_eq!(s.base_texture(), Some("diffuse_a"));
}

#[test]
fn parameters_that_are_not_textures_or_have_no_slot_are_skipped() {
    let mut m = Mem::new();
    let a = texture(&mut m, "diffuse_a");
    let s = sga_shader(&mut m, 1, &[a, 0], 2, &[(7, 1), (8, 12), (param::DIFFUSE_TEX, 0), (9, 4)]);
    let g = group(&mut m, &[s]);
    m.ptr(SYS + 0x10, g);
    let d = parse_ydr(&m.res(159)).unwrap();
    assert_eq!(d.shaders[0].samplers, [(param::DIFFUSE_TEX, "diffuse_a".to_string())], "a null texture is skipped");
}

#[test]
fn a_shader_without_a_parameter_block_has_no_textures() {
    let mut m = Mem::new();
    let a = texture(&mut m, "diffuse_a");
    let s = sga_shader(&mut m, 1, &[a], 1, &[(param::DIFFUSE_TEX, 0)]);
    m.ptr(s + 0x20, 0);
    let g = group(&mut m, &[s]);
    m.ptr(SYS + 0x10, g);
    assert!(parse_ydr(&m.res(159)).unwrap().shaders[0].textures.is_empty());
}

#[test]
fn texture_names_must_be_plain_and_short() {
    let mut m = Mem::new();
    let long = "x".repeat(128);
    let names = ["", "has space", "ünïcode", long.as_str(), "fine_name", "fine_name"];
    let textures: Vec<u64> = names.iter().map(|n| texture(&mut m, n)).collect();
    let params: Vec<(u32, u32)> = (0..6).map(|i| (100 + i, i * 4)).collect();
    let s = sga_shader(&mut m, 1, &textures, 6, &params);
    let g = group(&mut m, &[s]);
    m.ptr(SYS + 0x10, g);
    let shader = parse_ydr(&m.res(159)).unwrap().shaders.remove(0);
    assert_eq!(shader.textures, ["fine_name"], "a name used twice is listed once");
    assert_eq!(shader.samplers, [(104, "fine_name".to_string()), (105, "fine_name".to_string())]);
}

fn legacy_shader(m: &mut Mem, name_hash: u32, params: &[(u8, Option<u64>, u32)]) -> u64 {
    let s = m.alloc(0x20);
    let data: u64 = params.iter().map(|p| p.0 as u64).sum::<u64>() * 16;
    let block = m.alloc(params.len() * 16 + data as usize + params.len() * 4);
    for (i, (t, tex, hash)) in params.iter().enumerate() {
        m.u8(block + i as u64 * 16, *t);
        if let Some(tex) = tex {
            m.ptr(block + i as u64 * 16 + 8, *tex);
        }
        m.u32(block + params.len() as u64 * 16 + data + i as u64 * 4, *hash);
    }
    m.ptr(s, block);
    m.u32(s + 8, name_hash);
    m.u8(s + 0x10, params.len() as u8);
    s
}

#[test]
fn legacy_shaders_keep_their_textures_among_other_parameters() {
    let mut m = Mem::new();
    let (a, b) = (texture(&mut m, "diffuse_a"), texture(&mut m, "spec_b"));
    let s = legacy_shader(
        &mut m,
        0x77,
        &[(0, Some(a), param::DIFFUSE_SAMPLER), (1, None, 5), (0, Some(b), param::SPEC_SAMPLER), (0, None, 6)],
    );
    let g = group(&mut m, &[s]);
    m.ptr(SYS + 0x10, g);
    let d = parse_ydr(&m.res(VERSION_YDR_LEGACY)).unwrap();
    let shader = &d.shaders[0];
    assert_eq!(shader.name_hash, 0x77);
    assert_eq!(
        shader.samplers,
        [(param::DIFFUSE_SAMPLER, "diffuse_a".to_string()), (param::SPEC_SAMPLER, "spec_b".to_string())]
    );
    assert_eq!(shader.base_texture(), Some("diffuse_a"));
}

#[test]
fn at_most_512_shaders_are_read() {
    let mut m = Mem::new();
    let s = sga_shader(&mut m, 1, &[], 0, &[]);
    let g = group(&mut m, &vec![s; 600]);
    m.ptr(SYS + 0x10, g);
    assert_eq!(parse_ydr(&m.res(159)).unwrap().shaders.len(), 512);
}

#[test]
fn damaged_shaders_leave_the_drawable_without_any() {
    let mut m = Mem::new();
    let s = sga_shader(&mut m, 1, &[], 0, &[]);
    let g = group(&mut m, &[s, SYS + 0x10_0000]);
    m.ptr(SYS + 0x10, g);
    let res = m.res(159);
    assert!(read_shaders(&res, g, Gen::Enhanced).is_err());
    assert!(parse_ydr(&res).unwrap().shaders.is_empty());
}

#[test]
fn an_embedded_texture_dictionary_that_cannot_be_read_is_left_out() {
    let mut m = Mem::new();
    let g = group(&mut m, &[]);
    m.ptr(g + 8, SYS + 0x10_0000);
    m.ptr(SYS + 0x10, g);
    let res = m.res(159);
    assert!(parse_ydr(&res).unwrap().textures.is_none());
    assert!(parse_ydr_rdr2(&res).unwrap().textures.is_none());
}

/// A group whose texture dictionary is at `txd`.
fn group_with_dict(m: &mut Mem, txd: u64) -> u64 {
    let g = group(m, &[]);
    m.ptr(g + 8, txd);
    g
}

#[test]
fn a_drawable_carries_one_texture_dictionary() {
    let mut m = Mem::new();
    let g = group_with_dict(&mut m, SYS + 0x180);
    m.ptr(SYS + 0x10, g);
    let (enhanced, dicts) = embedded_texture_dicts(&m.res(159), "ydr").unwrap();
    assert!(enhanced);
    assert_eq!(dicts, [SYS + 0x180]);
}

#[test]
fn a_drawable_without_a_group_or_a_dictionary_carries_none() {
    let m = Mem::new();
    assert_eq!(embedded_texture_dicts(&m.res(165), "YDR").unwrap(), (false, Vec::new()));
    let mut m = Mem::new();
    let g = group_with_dict(&mut m, 0);
    m.ptr(SYS + 0x10, g);
    assert!(embedded_texture_dicts(&m.res(165), "ydr").unwrap().1.is_empty());
}

#[test]
fn a_fragment_and_its_parts_carry_each_dictionary_once() {
    let mut m = Mem::new();
    let body = m.alloc(0x80);
    let g = group_with_dict(&mut m, SYS + 0x180);
    m.ptr(body + 0x10, g);
    let part_a = m.alloc(0x80);
    let g2 = group_with_dict(&mut m, SYS + 0x180);
    m.ptr(part_a + 0x10, g2);
    let part_b = m.alloc(0x80);
    let g3 = group_with_dict(&mut m, SYS + 0x1C0);
    m.ptr(part_b + 0x10, g3);
    let lod = m.alloc(0x130);
    let list = m.alloc(24);
    let children: Vec<u64> = [part_a, part_b, 0]
        .iter()
        .map(|p| {
            let c = m.alloc(0xB0);
            m.ptr(c + 0xA0, *p);
            c
        })
        .collect();
    m.ptr(list, children[0]);
    m.ptr(list + 8, children[1]);
    m.ptr(list + 16, children[2]);
    m.ptr(lod + 0xD0, list);
    m.u8(lod + 0x11E, 3);
    let group = m.alloc(0x40);
    m.ptr(group + 0x10, lod);
    m.ptr(SYS + 0x30, body);
    m.ptr(SYS + 0xF0, group);
    let (enhanced, dicts) = embedded_texture_dicts(&m.res(VERSION_YFT_ENHANCED), "yft").unwrap();
    assert!(enhanced);
    assert_eq!(dicts, [SYS + 0x180, SYS + 0x1C0]);
}

#[test]
fn a_drawable_dictionary_carries_the_dictionaries_of_its_drawables() {
    let mut m = Mem::new();
    let a = m.alloc(0x80);
    let g = group_with_dict(&mut m, SYS + 0x180);
    m.ptr(a + 0x10, g);
    let b = m.alloc(0x80);
    let list = m.alloc(24);
    m.ptr(list, a);
    m.ptr(list + 8, b);
    m.ptr(SYS + 0x30, list);
    m.u16(SYS + 0x38, 3);
    let (_, dicts) = embedded_texture_dicts(&m.res(VERSION_YDR_LEGACY), "ydd").unwrap();
    assert_eq!(dicts, [SYS + 0x180]);
}

#[test]
fn texture_dictionaries_of_other_files_are_refused() {
    let m = Mem::new();
    assert_eq!(embedded_texture_dicts(&m.res(159), "ytd").unwrap_err().to_string(), "ytd files have no drawables");
    let m = Mem::new();
    assert_eq!(
        embedded_texture_dicts(&m.res(3), "ydr").unwrap_err().to_string(),
        "unsupported drawable resource version 3"
    );
}
