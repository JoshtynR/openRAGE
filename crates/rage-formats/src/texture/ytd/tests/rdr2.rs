use rage_resource::Resource;

use super::support::{Mem, SYS, Spec, dictionary};
use crate::texture::ytd::{
    Layout, VERSION_LEGACY, VERSION_RDR2, fit_single_level_pitch, parse_rdr2, parse_rdr2_at, rdr2_block_count,
    rdr2_level_grid,
};
use crate::texture::{Dimension, Format};

/// A texture of a synthetic RDR2 dictionary.
struct R2 {
    format: u8,
    width: u16,
    height: u16,
    levels: u8,
    depth: u16,
    dimension: u8,
    stored_blocks: u32,
    stride: u32,
    data: Vec<u8>,
}

impl Default for R2 {
    fn default() -> Self {
        Self {
            format: 71,
            width: 4,
            height: 4,
            levels: 1,
            depth: 1,
            dimension: 0,
            stored_blocks: 64,
            stride: 8,
            data: (0..512).map(|i| (i % 253) as u8).collect(),
        }
    }
}

fn dictionary_of(textures: &[R2]) -> Resource {
    let mut m = Mem::new(0x2000);
    m.u64(0x30, SYS + 0x40);
    m.u16(0x38, textures.len() as u16);
    for (i, r) in textures.iter().enumerate() {
        let t = 0x100 + i * 0x100;
        m.u64(0x40 + i * 8, SYS + t as u64);
        m.u32(t + 0x08, r.stored_blocks);
        m.u32(t + 0x0C, r.stride);
        m.u16(t + 0x18, r.width);
        m.u16(t + 0x1A, r.height);
        m.u16(t + 0x1C, r.depth);
        m.sys[t + 0x1E] = r.dimension;
        m.sys[t + 0x1F] = r.format;
        m.sys[t + 0x22] = r.levels;
        m.u64(t + 0x28, SYS + 0x1000 + (i * 0x40) as u64);
        m.text(0x1000 + i * 0x40, &format!("tex{i}"));
        m.u32(t + 0x40, 0x23);
        let ptr = m.push_gfx(&r.data);
        m.u64(t + 0x38, ptr);
    }
    m.resource(VERSION_RDR2)
}

#[test]
fn level_grids_hold_real_and_padded_block_counts() {
    assert_eq!(rdr2_level_grid(Format::BC1_UNORM, 4, 4, 1, 0), Some([1, 1, 8, 8]));
    assert_eq!(rdr2_level_grid(Format::BC1_UNORM, 20, 12, 1, 0), Some([5, 3, 8, 8]));
    assert_eq!(rdr2_level_grid(Format::BC1_UNORM, 20, 12, 3, 1), Some([3, 2, 8, 8]));
    assert_eq!(rdr2_level_grid(Format::B8G8R8A8_UNORM, 20, 3, 1, 0), Some([20, 3, 24, 8]));
    assert_eq!(rdr2_level_grid(Format::R8_UNORM, 20, 3, 1, 0), Some([20, 3, 32, 16]));
    assert_eq!(rdr2_level_grid(Format(200), 4, 4, 1, 0), None);
}

#[test]
fn block_counts_sum_all_levels_and_fail_for_unknown_formats() {
    assert_eq!(rdr2_block_count(Format::BC1_UNORM, 4, 4, 1), Some(64));
    assert_eq!(rdr2_block_count(Format::BC1_UNORM, 4, 4, 0), Some(0));
    assert_eq!(rdr2_block_count(Format(200), 4, 4, 2), None);
}

#[test]
fn a_single_block_texture_is_repacked_from_its_padded_grid() {
    let dict = parse_rdr2(&dictionary_of(&[R2::default()])).unwrap();
    assert!(dict.errors.is_empty(), "{:?}", dict.errors);
    assert_eq!((dict.layout, dict.version, dict.root.len()), (Layout::Rdr2, 2, 64));
    let t = &dict.textures[0];
    assert_eq!((t.name.as_str(), t.format, t.usage, t.data.len()), ("tex0", Format::BC1_UNORM, 3, 8));
    assert_eq!(t.data, (0..8).collect::<Vec<u8>>());
    assert_eq!(dict.stored[0].template.len(), 0xB0);
}

#[test]
fn rows_of_a_wider_texture_are_taken_from_their_padded_positions() {
    let r = R2 { width: 8, height: 8, ..R2::default() };
    let data = r.data.clone();
    let dict = parse_rdr2(&dictionary_of(&[r])).unwrap();
    let expected: Vec<u8> = [&data[0..16], &data[64..80]].concat();
    assert_eq!(dict.textures[0].data, expected);
}

#[test]
fn cube_and_volume_dimensions_are_decoded() {
    let cube = R2 { dimension: 2, depth: 0, stored_blocks: 384, data: vec![0; 3072], ..R2::default() };
    let volume = R2 { dimension: 3, depth: 2, stored_blocks: 128, data: vec![0; 1024], ..R2::default() };
    let dict = parse_rdr2(&dictionary_of(&[cube, volume])).unwrap();
    assert!(dict.errors.is_empty(), "{:?}", dict.errors);
    assert_eq!((dict.textures[0].dimension, dict.textures[0].depth), (Dimension::Cube, 6));
    assert_eq!((dict.textures[1].dimension, dict.textures[1].depth), (Dimension::Texture3D, 2));
    assert_eq!(dict.textures[0].data.len(), 48);
}

#[test]
fn a_size_that_does_not_match_the_stored_blocks_is_reported() {
    let r = R2 { stored_blocks: 63, ..R2::default() };
    let dict = parse_rdr2(&dictionary_of(&[r])).unwrap();
    assert_eq!(dict.errors, ["texture #0: tex0: stored size 63×8 does not match 4×4 BC1 with 1 levels and 1 slices"]);
}

#[test]
fn a_wrong_stride_is_a_size_mismatch() {
    let r = R2 { stride: 16, ..R2::default() };
    let dict = parse_rdr2(&dictionary_of(&[r])).unwrap();
    assert!(dict.errors[0].contains("stored size 64×16 does not match"), "{}", dict.errors[0]);
}

#[test]
fn an_unsupported_format_is_reported_by_name() {
    let r = R2 { format: 200, ..R2::default() };
    let dict = parse_rdr2(&dictionary_of(&[r])).unwrap();
    assert_eq!(dict.errors, ["texture #0: tex0: unsupported format DXGI 200"]);
}

#[test]
fn data_shorter_than_the_stored_size_is_out_of_bounds() {
    let r = R2 { data: vec![0; 100], ..R2::default() };
    let dict = parse_rdr2(&dictionary_of(&[r])).unwrap();
    assert!(dict.errors[0].contains("read of 512 bytes at 0x60000000"), "{}", dict.errors[0]);
}

#[test]
fn a_single_level_one_byte_texture_fits_an_irregular_pitch() {
    let r =
        R2 { format: 61, width: 20, height: 3, stored_blocks: 40 * 16, stride: 1, data: vec![7; 640], ..R2::default() };
    let dict = parse_rdr2(&dictionary_of(&[r])).unwrap();
    assert!(dict.errors.is_empty(), "{:?}", dict.errors);
    assert_eq!(dict.textures[0].data.len(), 60);
}

#[test]
fn the_pitch_fit_only_applies_to_single_level_textures_with_a_mismatch() {
    let mut grids = [[20, 3, 32, 16]];
    fit_single_level_pitch(&mut grids, 1, 32 * 16, 1);
    assert_eq!(grids, [[20, 3, 32, 16]]);
    fit_single_level_pitch(&mut grids, 1, 40 * 8, 1);
    assert_eq!(grids, [[20, 3, 40, 8]]);
    let mut grids = [[20, 3, 32, 16]];
    fit_single_level_pitch(&mut grids, 2, 40 * 8, 1);
    assert_eq!(grids, [[20, 3, 32, 16]]);
    fit_single_level_pitch(&mut grids, 1, 7, 1);
    assert_eq!(grids, [[20, 3, 32, 16]]);
}

#[test]
fn an_implausible_count_and_bad_pointers_are_errors() {
    let mut res = dictionary_of(&[R2::default()]);
    res.system[0x38..0x3A].copy_from_slice(&4097u16.to_le_bytes());
    assert_eq!(parse_rdr2(&res).unwrap_err().to_string(), "implausible texture count 4097");
    let mut res = dictionary_of(&[R2::default()]);
    res.system[0x40..0x48].copy_from_slice(&0x10u64.to_le_bytes());
    let dict = parse_rdr2_at(&res, Resource::ROOT).unwrap();
    assert_eq!(dict.errors, ["texture #0: pointer 0x38 is not a valid resource address"]);
}

#[test]
fn other_versions_are_read_with_the_gta_v_layouts() {
    let res = dictionary(Layout::Legacy, VERSION_LEGACY, &[Spec::default()]);
    let dict = parse_rdr2(&res).unwrap();
    assert_eq!((dict.layout, dict.textures.len()), (Layout::Legacy, 1));
}
