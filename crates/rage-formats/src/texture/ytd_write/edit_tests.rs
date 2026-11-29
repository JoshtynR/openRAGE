use rage_resource::Resource;

use super::*;
use crate::texture::{Dimension, Format};
use crate::ytd::{Stored, parse, parse_rdr2};

fn texture(name: &str, size: u32, format: Format, fill: u8) -> Texture {
    let t = Texture {
        name: name.into(),
        width: size,
        height: size,
        depth: 1,
        levels: 1,
        format,
        dimension: Dimension::Texture2D,
        usage: 20,
        data: Vec::new(),
    };
    let n = t.expected_size().unwrap();
    Texture { data: vec![fill; n], ..t }
}

fn dictionary(layout: Layout, textures: Vec<Texture>, pages_info: bool) -> TextureDictionary {
    let mut root = vec![0u8; 64];
    root[8] = pages_info as u8;
    TextureDictionary {
        stored: textures.iter().map(|_| Stored { template: vec![0; layout.texture_size()], data_ptr: 0 }).collect(),
        textures,
        errors: Vec::new(),
        layout,
        version: if layout == Layout::Enhanced { 5 } else { 13 },
        root,
    }
}

fn sample(layout: Layout) -> TextureDictionary {
    dictionary(
        layout,
        vec![texture("alpha", 8, Format::BC1_UNORM, 1), texture("beta", 4, Format::B8G8R8A8_UNORM, 2)],
        true,
    )
}

fn flags(file: &[u8]) -> (u32, u32) {
    let word = |i: usize| u32::from_le_bytes(file[i..i + 4].try_into().unwrap());
    (word(8), word(12))
}

/// A rebuilt dictionary as the resource a reader would see, with its parsed form and page flags.
fn written(layout: Layout) -> (Resource, TextureDictionary, (u32, u32)) {
    let file = rebuild(&sample(layout)).unwrap();
    let res = Resource::from_rsc7(&file).unwrap();
    let dict = parse(&res).unwrap();
    (res, dict, flags(&file))
}

fn find<'a>(d: &'a TextureDictionary, name: &str) -> &'a Texture {
    d.textures.iter().find(|t| t.name == name).unwrap()
}

#[test]
fn the_name_hash_ignores_case_and_hashes_nothing_to_zero() {
    assert_eq!(name_hash(""), 0);
    assert_eq!(name_hash("AdDeR"), name_hash("adder"));
    assert_ne!(name_hash("adder"), name_hash("adders"));
}

#[test]
fn usage_is_guessed_from_the_name() {
    for name in ["rock_n", "ROCK_N", "rock_normal_map"] {
        assert_eq!(guess_usage(name), 22, "{name}");
    }
    for name in ["rock_s", "rock_spec_a"] {
        assert_eq!(guess_usage(name), 23, "{name}");
    }
    for name in ["rock", "snow", "n_rock"] {
        assert_eq!(guess_usage(name), 20, "{name}");
    }
}

#[test]
fn block_counts_of_uncompressed_cube_and_volume_textures() {
    let t = |depth, levels, format| Texture { depth, levels, ..texture("t", 4, format, 0) };
    assert_eq!(gen9_block_count(&t(1, 3, Format::R8G8B8A8_UNORM)), 16 + 4 + 1);
    assert_eq!(gen9_block_count(&t(6, 1, Format::BC1_UNORM)), 6);
    assert_eq!(gen9_block_count(&t(0, 2, Format::BC1_UNORM)), 2);
}

#[test]
fn a_dictionary_with_unreadable_textures_is_not_rewritten() {
    let mut dict = sample(Layout::Legacy);
    dict.errors.push("texture #2: broken".into());
    let err = rebuild(&dict).unwrap_err();
    assert_eq!(err.to_string(), "dictionary has unreadable textures (texture #2: broken); refusing to rewrite it");
    let res = Resource { version: 13, system: Vec::new(), graphics: Vec::new() };
    assert!(apply(&res, 0, 0, &dict, &[]).is_err());
}

#[test]
fn pixel_data_shorter_than_the_format_requires_is_refused() {
    let (res, dict, (sf, gf)) = written(Layout::Legacy);
    let short = Texture { data: vec![0; 3], ..texture("alpha", 8, Format::BC1_UNORM, 0) };
    let err = apply(&res, sf, gf, &dict, &[Edit::Set(short)]).unwrap_err();
    assert_eq!(err.to_string(), "alpha: pixel data is shorter than its format and size require");
    let odd = Texture { format: Format(200), ..texture("alpha", 8, Format::BC1_UNORM, 0) };
    assert!(apply(&res, sf, gf, &dict, &[Edit::Set(odd)]).is_err());
}

#[test]
fn removing_a_missing_texture_names_it() {
    let (res, dict, (sf, gf)) = written(Layout::Legacy);
    let err = apply(&res, sf, gf, &dict, &[Edit::Remove("nope".into())]).unwrap_err();
    assert_eq!(err.to_string(), "nope: no such texture");
}

#[test]
fn no_edits_is_an_in_place_edit_that_changes_nothing() {
    let (res, dict, (sf, gf)) = written(Layout::Enhanced);
    let r = apply(&res, sf, gf, &dict, &[]).unwrap();
    assert!(r.in_place);
    assert_eq!((r.replaced, r.added, r.removed), (0, 0, 0));
    assert_eq!(Resource::from_rsc7(&r.file).unwrap().system, res.system);
    assert_eq!(Resource::from_rsc7(&r.file).unwrap().graphics, res.graphics);
}

#[test]
fn an_in_place_edit_counts_every_replacement_and_keeps_the_layout() {
    let (res, dict, (sf, gf)) = written(Layout::Legacy);
    let edits = [
        Edit::Set(texture("alpha", 8, Format::BC1_UNORM, 8)),
        Edit::Set(texture("BETA", 4, Format::B8G8R8A8_UNORM, 9)),
    ];
    let r = apply(&res, sf, gf, &dict, &edits).unwrap();
    assert!(r.in_place);
    assert_eq!((r.replaced, r.added, r.removed), (2, 0, 0));
    let back = Resource::from_rsc7(&r.file).unwrap();
    assert_eq!(back.system, res.system);
    let d = parse(&back).unwrap();
    assert_eq!((find(&d, "alpha").data[0], find(&d, "beta").data[0]), (8, 9));
}

#[test]
fn a_different_mip_count_or_size_forces_a_rebuild() {
    let (res, dict, (sf, gf)) = written(Layout::Legacy);
    let more_levels = Texture { levels: 2, data: vec![5; 40], ..texture("alpha", 8, Format::BC1_UNORM, 5) };
    let r = apply(&res, sf, gf, &dict, &[Edit::Set(more_levels)]).unwrap();
    assert!(!r.in_place);
    let d = parse(&Resource::from_rsc7(&r.file).unwrap()).unwrap();
    assert_eq!(find(&d, "alpha").levels, 2);
    let r = apply(&res, sf, gf, &dict, &[Edit::Set(texture("alpha", 16, Format::BC1_UNORM, 5))]).unwrap();
    assert!(!r.in_place);
}

#[test]
fn a_replacement_keeps_the_stored_name_and_usage_when_it_has_none() {
    let (res, dict, (sf, gf)) = written(Layout::Enhanced);
    let new = Texture { usage: 0, ..texture("ALPHA", 16, Format::BC3_UNORM, 5) };
    let r = apply(&res, sf, gf, &dict, &[Edit::Set(new)]).unwrap();
    let d = parse(&Resource::from_rsc7(&r.file).unwrap()).unwrap();
    let alpha = find(&d, "alpha");
    assert_eq!((alpha.usage, alpha.width, alpha.format), (20, 16, Format::BC3_UNORM));
    assert!(d.textures.iter().all(|t| t.name != "ALPHA"));
}

#[test]
fn an_added_texture_without_a_usage_gets_one_from_its_name() {
    let (res, dict, (sf, gf)) = written(Layout::Legacy);
    let edits = [
        Edit::Set(Texture { usage: 0, ..texture("rock_n", 4, Format::BC1_UNORM, 1) }),
        Edit::Set(Texture { usage: 0, ..texture("rock_s", 4, Format::BC1_UNORM, 1) }),
        Edit::Set(Texture { usage: 0, ..texture("rock", 4, Format::BC1_UNORM, 1) }),
        Edit::Set(Texture { usage: 24, ..texture("glow", 4, Format::BC1_UNORM, 1) }),
    ];
    let r = apply(&res, sf, gf, &dict, &edits).unwrap();
    assert_eq!((r.replaced, r.added, r.removed), (0, 4, 0));
    let d = parse(&Resource::from_rsc7(&r.file).unwrap()).unwrap();
    let usage: Vec<_> = ["rock_n", "rock_s", "rock", "glow"].iter().map(|n| find(&d, n).usage).collect();
    assert_eq!(usage, [22, 23, 20, 24]);
}

#[test]
fn the_rebuilt_hash_list_is_sorted() {
    let (res, dict, (sf, gf)) = written(Layout::Enhanced);
    let edits =
        [Edit::Set(texture("gamma", 4, Format::BC1_UNORM, 1)), Edit::Set(texture("delta", 4, Format::BC1_UNORM, 1))];
    let r = apply(&res, sf, gf, &dict, &edits).unwrap();
    let d = parse(&Resource::from_rsc7(&r.file).unwrap()).unwrap();
    let hashes: Vec<u32> = d.textures.iter().map(|t| name_hash(&t.name)).collect();
    assert!(hashes.windows(2).all(|w| w[0] <= w[1]), "{hashes:?}");
    assert_eq!(d.textures.len(), 4);
}

#[test]
fn adding_to_an_empty_dictionary_needs_a_template() {
    let dict = dictionary(Layout::Legacy, Vec::new(), true);
    let res = Resource { version: 13, system: Vec::new(), graphics: Vec::new() };
    let err = apply(&res, 0, 0, &dict, &[Edit::Set(texture("a", 4, Format::BC1_UNORM, 1))]).unwrap_err();
    assert_eq!(err.to_string(), "cannot add a texture to an empty dictionary (no template texture)");
}

#[test]
fn removing_the_last_texture_leaves_an_empty_dictionary() {
    let dict = dictionary(Layout::Enhanced, vec![texture("a", 4, Format::BC1_UNORM, 1)], true);
    let res = Resource { version: 5, system: Vec::new(), graphics: Vec::new() };
    let r = apply(&res, 0, 0, &dict, &[Edit::Remove("A".into())]).unwrap();
    assert_eq!((r.replaced, r.added, r.removed, r.in_place), (0, 0, 1, false));
    let d = parse(&Resource::from_rsc7(&r.file).unwrap()).unwrap();
    assert!(d.textures.is_empty() && d.errors.is_empty());
}

#[test]
fn a_legacy_dictionary_cannot_hold_dxgi_only_formats() {
    let dict = dictionary(Layout::Legacy, vec![texture("a", 4, Format::BC6H_UF16, 1)], true);
    let err = rebuild(&dict).unwrap_err();
    assert_eq!(err.to_string(), "a: BC6H_UF16 is not available in GTA V Legacy");
}

#[test]
fn an_enhanced_dictionary_keeps_dxgi_only_formats() {
    let dict = dictionary(Layout::Enhanced, vec![texture("a", 4, Format::BC6H_UF16, 1)], true);
    let d = parse(&Resource::from_rsc7(&rebuild(&dict).unwrap()).unwrap()).unwrap();
    assert_eq!(d.textures[0].format, Format::BC6H_UF16);
}

#[test]
fn rdr2_and_gta4_dictionaries_cannot_be_rebuilt() {
    let rdr2 = rebuild(&dictionary(Layout::Rdr2, vec![texture("a", 4, Format::BC1_UNORM, 1)], true)).unwrap_err();
    assert_eq!(rdr2.to_string(), "Red Dead Redemption 2 texture dictionaries cannot be written yet");
    let gta4 = rebuild(&dictionary(Layout::Gta4, vec![texture("a", 4, Format::BC1_UNORM, 1)], true)).unwrap_err();
    assert_eq!(gta4.to_string(), "GTA IV texture dictionaries cannot be written yet");
}

#[test]
fn a_texture_in_an_unsupported_format_cannot_be_rebuilt() {
    let t = Texture { format: Format(200), data: vec![0; 16], ..texture("a", 4, Format::BC1_UNORM, 1) };
    let err = rebuild(&dictionary(Layout::Enhanced, vec![t], true)).unwrap_err();
    assert_eq!(err.to_string(), "a: unsupported format");
}

#[test]
fn a_dictionary_without_a_pages_info_block_is_rebuilt_without_one() {
    let with = rebuild(&dictionary(Layout::Legacy, vec![texture("a", 4, Format::BC1_UNORM, 1)], true)).unwrap();
    let without = rebuild(&dictionary(Layout::Legacy, vec![texture("a", 4, Format::BC1_UNORM, 1)], false)).unwrap();
    let info = |f: &[u8]| Resource::from_rsc7(f).unwrap().u64(Resource::ROOT + 8).unwrap();
    assert_ne!(info(&with), 0);
    assert_eq!(info(&without), 0);
    assert_eq!(parse(&Resource::from_rsc7(&without).unwrap()).unwrap().textures.len(), 1);
}

#[test]
fn legacy_fields_hold_size_stride_format_and_usage() {
    let mut t = vec![0u8; 144];
    let tex = Texture { depth: 1, levels: 2, usage: 0x2B, ..texture("a", 8, Format::B8G8R8A8_UNORM, 0) };
    write_fields(Layout::Legacy, &mut t, &tex, false).unwrap();
    assert_eq!(&t[0x50..0x58], &[8, 0, 8, 0, 1, 0, 32, 0]);
    assert_eq!(u32::from_le_bytes(t[0x58..0x5C].try_into().unwrap()), 21);
    assert_eq!(t[0x5D], 2);
    assert_eq!(u32::from_le_bytes(t[0x40..0x44].try_into().unwrap()), 0x0B);
}

#[test]
fn enhanced_fields_hold_blocks_size_format_and_usage() {
    let mut t = vec![0u8; 128];
    t[0x40..0x44].copy_from_slice(&0xFFE0u32.to_le_bytes());
    let tex = Texture { levels: 3, usage: 22, ..texture("a", 16, Format::BC7_UNORM, 0) };
    write_fields(Layout::Enhanced, &mut t, &tex, true).unwrap();
    assert_eq!(u32::from_le_bytes(t[0x08..0x0C].try_into().unwrap()), 16 + 4 + 1);
    assert_eq!(u32::from_le_bytes(t[0x0C..0x10].try_into().unwrap()), 16);
    assert_eq!(&t[0x18..0x1E], &[16, 0, 16, 0, 1, 0]);
    assert_eq!((t[0x1F], t[0x22]), (98, 3));
    assert_eq!(u32::from_le_bytes(t[0x40..0x44].try_into().unwrap()), 0xFFF6);
}

#[test]
fn a_zero_usage_leaves_the_stored_usage_alone_unless_the_texture_is_new() {
    let tex = Texture { usage: 0, ..texture("a", 4, Format::BC1_UNORM, 0) };
    let mut old = vec![0u8; 128];
    old[0x40] = 0x15;
    write_fields(Layout::Enhanced, &mut old, &tex, false).unwrap();
    assert_eq!(old[0x40], 0x15);
    write_fields(Layout::Enhanced, &mut old, &tex, true).unwrap();
    assert_eq!(old[0x40], 0);
}

#[test]
fn rdr2_edits_need_a_readable_rdr2_dictionary() {
    let res = Resource { version: 2, system: Vec::new(), graphics: Vec::new() };
    let mut dict = sample(Layout::Rdr2);
    dict.errors.push("texture #0: broken".into());
    let err = rdr2_error(apply_rdr2(&res, &dict, &[]));
    assert!(err.starts_with("dictionary has unreadable textures"), "{err}");
    let err = rdr2_error(apply_rdr2(&res, &sample(Layout::Legacy), &[]));
    assert_eq!(err, "not a Red Dead Redemption 2 dictionary (version 2)");
}

fn rdr2_error(result: Result<Resource, ResourceError>) -> String {
    match result {
        Err(e) => e.to_string(),
        Ok(_) => panic!("expected an error"),
    }
}

/// An RDR2 dictionary with one 8×8 BC1 texture "sky": 2×2 blocks in an 8×8 padded grid.
fn rdr2_resource() -> Resource {
    let mut system = vec![0u8; 0x400];
    let put = |s: &mut [u8], at: usize, v: &[u8]| s[at..at + v.len()].copy_from_slice(v);
    put(&mut system, 0x30, &0x5000_0040u64.to_le_bytes());
    put(&mut system, 0x38, &1u16.to_le_bytes());
    put(&mut system, 0x40, &0x5000_0100u64.to_le_bytes());
    let t = 0x100;
    put(&mut system, t + 0x08, &64u32.to_le_bytes());
    put(&mut system, t + 0x0C, &8u32.to_le_bytes());
    put(&mut system, t + 0x18, &[8, 0, 8, 0, 1, 0]);
    system[t + 0x1F] = 71;
    system[t + 0x22] = 1;
    put(&mut system, t + 0x28, &0x5000_0300u64.to_le_bytes());
    put(&mut system, t + 0x38, &0x6000_0000u64.to_le_bytes());
    put(&mut system, 0x300, b"sky\0");
    Resource { version: 2, system, graphics: vec![0xEE; 512] }
}

#[test]
fn rdr2_pixels_are_written_into_the_padded_layout() {
    let res = rdr2_resource();
    let dict = parse_rdr2(&res).unwrap();
    assert_eq!(dict.textures[0].data.len(), 32);
    let new = Texture { data: (1..=32).collect(), ..dict.textures[0].clone() };
    let out = apply_rdr2(&res, &dict, &[Edit::Set(new.clone())]).unwrap();
    assert_eq!(&out.graphics[0..16], &new.data[0..16]);
    assert_eq!(&out.graphics[16..64], &[0xEE; 48]);
    assert_eq!(&out.graphics[64..80], &new.data[16..32]);
    assert_eq!(out.system, res.system);
    assert_eq!(parse_rdr2(&out).unwrap().textures[0].data, new.data);
}

#[test]
fn rdr2_edits_other_than_same_shape_replacements_are_refused() {
    let res = rdr2_resource();
    let dict = parse_rdr2(&res).unwrap();
    let err = rdr2_error(apply_rdr2(&res, &dict, &[Edit::Remove("sky".into())]));
    assert_eq!(err, "sky: removing textures from RDR2 dictionaries is not supported yet");
    let other = Texture { name: "cloud".into(), ..dict.textures[0].clone() };
    let err = rdr2_error(apply_rdr2(&res, &dict, &[Edit::Set(other)]));
    assert_eq!(err, "cloud: adding textures to RDR2 dictionaries is not supported yet");
    let bigger = texture("SKY", 16, Format::BC1_UNORM, 1);
    let err = rdr2_error(apply_rdr2(&res, &dict, &[Edit::Set(bigger)]));
    assert!(err.starts_with("SKY: RDR2 textures can only be replaced"), "{err}");
    assert!(err.contains("(BC1 8×8, 1 levels; the new one is BC1 16×16, 1 levels)"), "{err}");
}
