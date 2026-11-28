use crate::texture::{Dimension, Format, Texture};

fn texture(format: Format, width: u32, height: u32, data: Vec<u8>) -> Texture {
    Texture {
        name: "t".into(),
        width,
        height,
        depth: 1,
        levels: 1,
        format,
        dimension: Dimension::Texture2D,
        usage: 0,
        data,
    }
}

fn rgba(format: Format, width: u32, height: u32, data: &[u8]) -> Vec<u8> {
    texture(format, width, height, data.to_vec()).to_rgba().expect("decodable")
}

fn halves(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

#[test]
fn rgba8_is_copied_and_srgb_decodes_the_same() {
    let data = [1, 2, 3, 4, 5, 6, 7, 8];
    assert_eq!(rgba(Format::R8G8B8A8_UNORM, 2, 1, &data), data);
    assert_eq!(rgba(Format::R8G8B8A8_UNORM_SRGB, 2, 1, &data), data);
}

#[test]
fn bgra8_swaps_red_and_blue_and_keeps_alpha() {
    let data = [10, 20, 30, 40, 50, 60, 70, 80];
    assert_eq!(rgba(Format::B8G8R8A8_UNORM, 2, 1, &data), [30, 20, 10, 40, 70, 60, 50, 80]);
    assert_eq!(rgba(Format::B8G8R8A8_UNORM_SRGB, 2, 1, &data), [30, 20, 10, 40, 70, 60, 50, 80]);
}

#[test]
fn bgrx8_forces_opaque_alpha() {
    assert_eq!(rgba(Format::B8G8R8X8_UNORM, 1, 1, &[10, 20, 30, 0]), [30, 20, 10, 255]);
}

#[test]
fn single_channel_8bit_formats() {
    assert_eq!(rgba(Format::R8_UNORM, 2, 1, &[7, 200]), [7, 7, 7, 255, 200, 200, 200, 255]);
    assert_eq!(rgba(Format::A8_UNORM, 2, 1, &[7, 200]), [255, 255, 255, 7, 255, 255, 255, 200]);
}

#[test]
fn two_channel_8bit_fills_blue_with_zero() {
    assert_eq!(rgba(Format::R8G8_UNORM, 1, 1, &[9, 99]), [9, 99, 0, 255]);
}

#[test]
fn r16_unorm_uses_the_high_byte_as_grey() {
    assert_eq!(rgba(Format::R16_UNORM, 1, 1, &[0x34, 0x12]), [0x12, 0x12, 0x12, 255]);
}

#[test]
fn packed_565_expands_channels() {
    assert_eq!(rgba(Format::B5G6R5_UNORM, 1, 1, &halves(&[0xF800])), [255, 0, 0, 255]);
    assert_eq!(rgba(Format::B5G6R5_UNORM, 1, 1, &halves(&[0x07E0])), [0, 255, 0, 255]);
    assert_eq!(rgba(Format::B5G6R5_UNORM, 1, 1, &halves(&[0x001F])), [0, 0, 255, 255]);
}

#[test]
fn packed_5551_uses_the_top_bit_as_alpha() {
    assert_eq!(rgba(Format::B5G5R5A1_UNORM, 1, 1, &halves(&[0xFC00])), [255, 0, 0, 255]);
    assert_eq!(rgba(Format::B5G5R5A1_UNORM, 1, 1, &halves(&[0x7C00])), [255, 0, 0, 0]);
}

#[test]
fn packed_4444_reads_nibbles() {
    assert_eq!(rgba(Format::B4G4R4A4_UNORM, 1, 1, &halves(&[0xA5C3])), [85, 204, 51, 170]);
}

#[test]
fn half_float_rgba_is_clamped_to_unit_range() {
    let data = halves(&[0x3C00, 0x3800, 0x0000, 0xBC00]);
    assert_eq!(rgba(Format::R16G16B16A16_FLOAT, 1, 1, &data), [255, 128, 0, 0]);
}

#[test]
fn float32_rgba_is_clamped_to_unit_range() {
    let data: Vec<u8> = [1.0f32, 0.5, 2.0, -1.0].iter().flat_map(|v| v.to_le_bytes()).collect();
    assert_eq!(rgba(Format::R32G32B32A32_FLOAT, 1, 1, &data), [255, 128, 255, 0]);
}

#[test]
fn r11g11b10_decodes_small_floats() {
    let v: u32 = 960 | (480 << 22);
    assert_eq!(rgba(Format::R11G11B10_FLOAT, 1, 1, &v.to_le_bytes()), [255, 0, 255, 255]);
    let infinite: u32 = 0x7C0;
    assert_eq!(rgba(Format::R11G11B10_FLOAT, 1, 1, &infinite.to_le_bytes()), [255, 0, 0, 255]);
    let denormal: u32 = 1;
    assert_eq!(rgba(Format::R11G11B10_FLOAT, 1, 1, &denormal.to_le_bytes()), [0, 0, 0, 255]);
}

#[test]
fn r10g10b10a2_scales_each_channel() {
    let v: u32 = 0x3FF | (0x3FF << 20) | (3 << 30);
    assert_eq!(rgba(Format::R10G10B10A2_UNORM, 1, 1, &v.to_le_bytes()), [255, 0, 255, 255]);
    let v: u32 = 0x1FF | (1 << 30);
    assert_eq!(rgba(Format::R10G10B10A2_UNORM, 1, 1, &v.to_le_bytes()), [127, 0, 0, 85]);
}

#[test]
fn single_channel_floats_are_scaled_to_their_range() {
    let data: Vec<u8> = [2.0f32, 10.0, 6.0, 10.0].iter().flat_map(|v| v.to_le_bytes()).collect();
    assert_eq!(
        rgba(Format::R32_FLOAT, 2, 2, &data),
        [0, 0, 0, 255, 255, 255, 255, 255, 128, 128, 128, 255, 255, 255, 255, 255]
    );
}

#[test]
fn single_channel_floats_of_one_value_decode_to_black() {
    let data: Vec<u8> = [3.0f32, 3.0].iter().flat_map(|v| v.to_le_bytes()).collect();
    assert_eq!(rgba(Format::R32_FLOAT, 2, 1, &data), [0, 0, 0, 255, 0, 0, 0, 255]);
}

#[test]
fn single_channel_floats_ignore_non_finite_values_for_the_range() {
    let data: Vec<u8> = [0.0f32, 4.0, f32::NAN].iter().flat_map(|v| v.to_le_bytes()).collect();
    let out = rgba(Format::R32_FLOAT, 3, 1, &data);
    assert_eq!(&out[..8], &[0, 0, 0, 255, 255, 255, 255, 255]);
    assert_eq!(out[11], 255);
}

#[test]
fn single_channel_half_floats_are_scaled_too() {
    let out = rgba(Format::R16_FLOAT, 2, 1, &halves(&[0x4000, 0x4400]));
    assert_eq!(out, [0, 0, 0, 255, 255, 255, 255, 255]);
}

#[test]
fn formats_without_a_decoder_give_none() {
    for format in [Format::R16G16B16A16_UNORM, Format::R16G16_UNORM, Format(200)] {
        let t = texture(format, 1, 1, vec![0; 16]);
        assert_eq!(t.to_rgba(), None, "code {}", format.0);
    }
}

#[test]
fn too_little_data_gives_none() {
    assert_eq!(texture(Format::R8G8B8A8_UNORM, 2, 2, vec![0; 15]).to_rgba(), None);
    assert_eq!(texture(Format::BC1_UNORM, 4, 4, vec![0; 7]).to_rgba(), None);
}

#[test]
fn extra_data_after_the_top_level_is_ignored() {
    let out = rgba(Format::R8_UNORM, 1, 1, &[5, 1, 2, 3]);
    assert_eq!(out, [5, 5, 5, 255]);
}

#[test]
fn zero_sized_textures_decode_as_one_texel() {
    assert_eq!(rgba(Format::R8_UNORM, 0, 0, &[9]), [9, 9, 9, 255]);
}

#[test]
fn bc1_decodes_endpoints_and_interpolations() {
    let block = [0x00, 0xF8, 0xE0, 0x07, 0b1110_0100, 0, 0, 0];
    let out = rgba(Format::BC1_UNORM, 4, 4, &block);
    assert_eq!(&out[..4], &[255, 0, 0, 255]);
    assert_eq!(&out[4..8], &[0, 255, 0, 255]);
    assert_eq!(&out[8..12], &[170, 85, 0, 255]);
    assert_eq!(&out[12..16], &[85, 170, 0, 255]);
    assert_eq!(out.len(), 64);
}

#[test]
fn bc1_three_colour_mode_uses_black_for_index_three() {
    let block = [0xE0, 0x07, 0x00, 0xF8, 0b0000_0011, 0, 0, 0];
    let out = rgba(Format::BC1_UNORM, 4, 4, &block);
    assert_eq!(&out[..4], &[0, 0, 0, 255]);
}

#[test]
fn bc2_uses_explicit_four_bit_alpha() {
    let mut block = vec![0xF0, 0xFF, 0, 0, 0, 0, 0, 0];
    block.extend_from_slice(&[0x00, 0xF8, 0x00, 0xF8, 0, 0, 0, 0]);
    let out = rgba(Format::BC2_UNORM, 4, 4, &block);
    assert_eq!(&out[..4], &[255, 0, 0, 0]);
    assert_eq!(&out[4..8], &[255, 0, 0, 255]);
}

#[test]
fn bc3_interpolates_alpha_between_its_endpoints() {
    let mut block = vec![255, 0, 0, 0, 0, 0, 0, 0];
    block.extend_from_slice(&[0x00, 0xF8, 0x00, 0xF8, 0, 0, 0, 0]);
    let out = rgba(Format::BC3_UNORM, 4, 4, &block);
    assert_eq!(&out[..4], &[255, 0, 0, 255]);
    assert_eq!(out[7], 255);
}

#[test]
fn bc4_and_bc5_decode_their_channels() {
    let bc4 = rgba(Format::BC4_UNORM, 4, 4, &[200, 100, 0, 0, 0, 0, 0, 0]);
    assert_eq!(&bc4[..4], &[200, 0, 0, 255]);
    let mut bc5 = vec![200, 100, 0, 0, 0, 0, 0, 0];
    bc5.extend_from_slice(&[50, 10, 0, 0, 0, 0, 0, 0]);
    let out = rgba(Format::BC5_UNORM, 4, 4, &bc5);
    assert_eq!(&out[..3], &[200, 50, 0]);
}

#[test]
fn bc6h_and_bc7_decode_to_a_full_size_image() {
    for format in [Format::BC6H_UF16, Format::BC6H_SF16, Format::BC7_UNORM, Format::BC7_UNORM_SRGB] {
        let mut block = vec![0u8; 16];
        block[0] = 0x40;
        let out = rgba(format, 4, 4, &block);
        assert_eq!(out.len(), 64, "code {}", format.0);
    }
}

#[test]
fn blocks_are_laid_out_row_by_row() {
    let red = [0x00, 0xF8, 0x00, 0xF8, 0, 0, 0, 0];
    let blue = [0x1F, 0x00, 0x1F, 0x00, 0, 0, 0, 0];
    let data: Vec<u8> = [red, blue].concat();
    let out = rgba(Format::BC1_UNORM, 8, 4, &data);
    assert_eq!(&out[..4], &[255, 0, 0, 255]);
    assert_eq!(&out[16..20], &[0, 0, 255, 255]);
}

#[test]
fn codes_at_the_edges_of_the_block_ranges_decode() {
    let t = texture(Format(70), 4, 4, vec![0; 8]);
    assert!(t.to_rgba().is_some());
    let t = texture(Format(94), 4, 4, vec![0; 16]);
    assert!(t.to_rgba().is_some());
}
