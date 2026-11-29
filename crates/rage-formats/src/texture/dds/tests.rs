use super::*;

fn texture(format: Format, width: u32, height: u32, levels: u32, dimension: Dimension, depth: u32) -> Texture {
    let t = Texture { name: "t".into(), width, height, depth, levels, format, dimension, usage: 0, data: Vec::new() };
    let size = t.expected_size().unwrap();
    Texture { data: (0..size).map(|i| (i % 251) as u8).collect(), ..t }
}

fn tex2d(format: Format, width: u32, height: u32, levels: u32) -> Texture {
    texture(format, width, height, levels, Dimension::Texture2D, 1)
}

fn word(file: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(file[at..at + 4].try_into().unwrap())
}

/// A DDS file with a legacy pixel format block, `data_len` bytes of body.
fn legacy(flags: u32, cc: &[u8; 4], bits: u32, masks: [u32; 4], size: (u32, u32), data_len: usize) -> Vec<u8> {
    let mut file = vec![0u8; 128 + data_len];
    file[..4].copy_from_slice(b"DDS ");
    let mut set = |at: usize, v: u32| file[at..at + 4].copy_from_slice(&v.to_le_bytes());
    set(4, 124);
    set(12, size.0);
    set(16, size.1);
    set(76, 32);
    set(80, flags);
    set(84, u32::from_le_bytes(*cc));
    set(88, bits);
    for (i, m) in masks.iter().enumerate() {
        set(92 + i * 4, *m);
    }
    file
}

#[test]
fn legacy_formats_write_their_fourcc_or_masks() {
    let dxt = [
        (Format::BC1_UNORM, b"DXT1"),
        (Format::BC2_UNORM, b"DXT3"),
        (Format::BC3_UNORM, b"DXT5"),
        (Format::BC4_UNORM, b"ATI1"),
        (Format::BC5_UNORM, b"ATI2"),
    ];
    for (format, cc) in dxt {
        let dds = to_dds(&tex2d(format, 8, 8, 1));
        assert_eq!(word(&dds, 80), DDPF_FOURCC);
        assert_eq!(&dds[84..88], cc);
        assert_eq!(dds.len(), 128 + format.pitch(8, 8).unwrap().1);
    }
    let dds = to_dds(&tex2d(Format::B8G8R8A8_UNORM, 4, 4, 1));
    assert_eq!(word(&dds, 80), DDPF_RGB | DDPF_ALPHAPIXELS);
    assert_eq!(word(&dds, 88), 32);
    assert_eq!(
        [word(&dds, 92), word(&dds, 96), word(&dds, 100), word(&dds, 104)],
        [0xFF0000, 0xFF00, 0xFF, 0xFF00_0000]
    );
    let dds = to_dds(&tex2d(Format::A8_UNORM, 4, 4, 1));
    assert_eq!((word(&dds, 80), word(&dds, 88), word(&dds, 104)), (DDPF_ALPHA, 8, 0xFF));
    let dds = to_dds(&tex2d(Format::R8_UNORM, 4, 4, 1));
    assert_eq!((word(&dds, 80), word(&dds, 88), word(&dds, 92)), (DDPF_LUMINANCE, 8, 0xFF));
}

#[test]
fn dxgi_only_formats_get_a_dx10_header() {
    for format in [Format::BC6H_UF16, Format::BC7_UNORM_SRGB, Format::R8G8B8A8_UNORM_SRGB, Format::R16G16B16A16_FLOAT] {
        let t = tex2d(format, 4, 4, 1);
        let dds = to_dds(&t);
        assert_eq!(&dds[84..88], b"DX10");
        assert_eq!(word(&dds, 128), format.0);
        assert_eq!(word(&dds, 132), 3);
        assert_eq!(word(&dds, 140), 1);
        assert_eq!(&dds[148..], &t.data[..]);
    }
}

#[test]
fn header_flags_depend_on_compression_levels_and_dimension() {
    let dds = to_dds(&tex2d(Format::BC1_UNORM, 8, 8, 1));
    assert_eq!(word(&dds, 8) & DDSD_LINEARSIZE, DDSD_LINEARSIZE);
    assert_eq!(word(&dds, 8) & DDSD_PITCH, 0);
    assert_eq!(word(&dds, 20), 32);
    assert_eq!(word(&dds, 108), DDSCAPS_TEXTURE);
    let dds = to_dds(&tex2d(Format::B8G8R8A8_UNORM, 8, 8, 3));
    assert_eq!(word(&dds, 8) & DDSD_PITCH, DDSD_PITCH);
    assert_eq!(word(&dds, 20), 32);
    assert_eq!(word(&dds, 28), 3);
    assert_eq!(word(&dds, 108), DDSCAPS_TEXTURE | DDSCAPS_MIPMAP | DDSCAPS_COMPLEX);
}

#[test]
fn levels_of_zero_are_written_as_one() {
    let mut t = tex2d(Format::BC1_UNORM, 4, 4, 1);
    t.levels = 0;
    assert_eq!(word(&to_dds(&t), 28), 1);
}

#[test]
fn a_cube_map_sets_the_cube_caps_and_round_trips() {
    let t = texture(Format::BC1_UNORM, 8, 8, 2, Dimension::Cube, 6);
    let dds = to_dds(&t);
    assert_eq!(word(&dds, 112), DDSCAPS2_CUBEMAP_ALL);
    assert_eq!(word(&dds, 108) & DDSCAPS_COMPLEX, DDSCAPS_COMPLEX);
    let back = from_dds("cube", &dds).unwrap();
    assert_eq!((back.dimension, back.depth, back.levels), (Dimension::Cube, 6, 2));
    assert_eq!(back.data, t.data);
}

#[test]
fn a_dx10_cube_map_sets_the_misc_flag_and_round_trips() {
    let t = texture(Format::BC7_UNORM, 4, 4, 1, Dimension::Cube, 6);
    let dds = to_dds(&t);
    assert_eq!(word(&dds, 136), 4);
    let back = from_dds("cube", &dds).unwrap();
    assert_eq!((back.dimension, back.depth, back.format), (Dimension::Cube, 6, Format::BC7_UNORM));
    assert_eq!(back.data, t.data);
}

#[test]
fn a_volume_texture_stores_its_depth_and_round_trips() {
    let t = texture(Format::R8G8B8A8_UNORM, 4, 4, 1, Dimension::Texture3D, 3);
    let dds = to_dds(&t);
    assert_eq!(word(&dds, 8) & DDSD_DEPTH, DDSD_DEPTH);
    assert_eq!(word(&dds, 24), 3);
    assert_eq!(word(&dds, 112), DDSCAPS2_VOLUME);
    let back = from_dds("vol", &dds).unwrap();
    assert_eq!((back.dimension, back.depth), (Dimension::Texture3D, 3));
    assert_eq!(back.data, t.data);
}

#[test]
fn a_dx10_volume_texture_uses_the_3d_resource_dimension() {
    let t = texture(Format::BC7_UNORM, 4, 4, 1, Dimension::Texture3D, 2);
    let dds = to_dds(&t);
    assert_eq!(word(&dds, 132), 4);
    let back = from_dds("vol", &dds).unwrap();
    assert_eq!((back.dimension, back.depth), (Dimension::Texture3D, 2));
}

#[test]
fn a_texture_array_in_a_legacy_format_still_gets_a_dx10_header() {
    let t = texture(Format::BC1_UNORM, 4, 4, 1, Dimension::Texture2D, 4);
    let dds = to_dds(&t);
    assert_eq!(&dds[84..88], b"DX10");
    assert_eq!(word(&dds, 140), 4);
    assert_eq!(from_dds("a", &dds).unwrap().depth, 4);
}

#[test]
fn every_writable_format_round_trips() {
    let formats = [
        Format::BC1_UNORM,
        Format::BC2_UNORM,
        Format::BC3_UNORM,
        Format::BC4_UNORM,
        Format::BC5_UNORM,
        Format::BC6H_UF16,
        Format::BC7_UNORM,
        Format::B8G8R8A8_UNORM,
        Format::B8G8R8X8_UNORM,
        Format::R8G8B8A8_UNORM,
        Format::R8G8B8A8_UNORM_SRGB,
        Format::B5G5R5A1_UNORM,
        Format::B5G6R5_UNORM,
        Format::A8_UNORM,
        Format::R8_UNORM,
        Format::R16G16B16A16_FLOAT,
    ];
    for format in formats {
        let t = tex2d(format, 8, 4, 3);
        let back = from_dds("t", &to_dds(&t)).unwrap_or_else(|e| panic!("{}: {e}", format.name()));
        assert_eq!((back.format, back.width, back.height, back.levels), (format, 8, 4, 3), "{}", format.name());
        assert_eq!(back.data, t.data, "{}", format.name());
        assert_eq!(back.name, "t");
    }
}

#[test]
fn trailing_bytes_after_the_pixels_are_dropped() {
    let t = tex2d(Format::R8_UNORM, 4, 4, 1);
    let mut dds = to_dds(&t);
    dds.extend_from_slice(&[9, 9, 9]);
    assert_eq!(from_dds("t", &dds).unwrap().data, t.data);
}

#[test]
fn a_file_without_the_magic_is_not_dds() {
    let mut dds = to_dds(&tex2d(Format::R8_UNORM, 4, 4, 1));
    dds[0] = b'X';
    assert_eq!(from_dds("t", &dds).unwrap_err(), DdsError::NotDds);
}

#[test]
fn a_file_shorter_than_the_header_is_not_dds() {
    let dds = to_dds(&tex2d(Format::R8_UNORM, 4, 4, 1));
    assert!(matches!(from_dds("t", &dds[..127]), Err(DdsError::NotDds)));
    assert!(matches!(from_dds("t", &[]), Err(DdsError::NotDds)));
}

#[test]
fn a_dx10_header_cut_short_is_reported() {
    let dds = to_dds(&tex2d(Format::BC7_UNORM, 4, 4, 1));
    for len in [128, 140, 147] {
        assert!(matches!(from_dds("t", &dds[..len]), Err(DdsError::TruncatedHeader)), "len {len}");
    }
}

#[test]
fn missing_pixel_data_reports_both_sizes() {
    let dds = to_dds(&tex2d(Format::B8G8R8A8_UNORM, 4, 4, 1));
    let err = from_dds("t", &dds[..dds.len() - 1]).unwrap_err();
    assert_eq!(err, DdsError::TooShort { have: 63, need: 64 });
    assert_eq!(err.to_string(), "DDS data too short: 63 bytes, 64 expected");
}

#[test]
fn a_header_only_dx10_file_needs_all_of_its_pixels() {
    let dds = to_dds(&tex2d(Format::BC7_UNORM, 4, 4, 1));
    assert_eq!(from_dds("t", &dds[..148]).unwrap_err(), DdsError::TooShort { have: 0, need: 16 });
}

#[test]
fn an_unknown_fourcc_is_named_in_the_error() {
    let file = legacy(DDPF_FOURCC, b"ABCD", 0, [0; 4], (4, 4), 64);
    let err = from_dds("t", &file).unwrap_err();
    assert_eq!(err, DdsError::UnsupportedFourCc("ABCD".into()));
    assert_eq!(err.to_string(), "unsupported DDS FourCC \"ABCD\"");
}

#[test]
fn alternative_fourcc_spellings_are_accepted() {
    let cases = [
        (b"DXT2", Format::BC2_UNORM),
        (b"DXT4", Format::BC3_UNORM),
        (b"BC4U", Format::BC4_UNORM),
        (b"BC5U", Format::BC5_UNORM),
        (b"DXT1", Format::BC1_UNORM),
    ];
    for (cc, format) in cases {
        let file = legacy(DDPF_FOURCC, cc, 0, [0; 4], (4, 4), 16);
        assert_eq!(from_dds("t", &file).unwrap().format, format);
    }
}

#[test]
fn masked_formats_are_recognised_by_bit_count_and_red_mask() {
    let rgb = DDPF_RGB;
    let rgba = DDPF_RGB | DDPF_ALPHAPIXELS;
    let cases = [
        (rgba, 32, 0xFF0000, Format::B8G8R8A8_UNORM),
        (rgb, 32, 0xFF0000, Format::B8G8R8X8_UNORM),
        (rgba, 32, 0xFF, Format::R8G8B8A8_UNORM),
        (rgba, 16, 0x7C00, Format::B5G5R5A1_UNORM),
        (rgb, 16, 0xF800, Format::B5G6R5_UNORM),
        (DDPF_ALPHA, 8, 0, Format::A8_UNORM),
        (DDPF_LUMINANCE, 8, 0xFF, Format::R8_UNORM),
    ];
    for (flags, bits, red, format) in cases {
        let file = legacy(flags, b"\0\0\0\0", bits, [red, 0, 0, 0], (4, 4), 64);
        assert_eq!(from_dds("t", &file).unwrap().format, format, "flags {flags:#x} bits {bits}");
    }
}

#[test]
fn an_unknown_mask_layout_is_an_unsupported_pixel_format() {
    let file = legacy(DDPF_RGB, b"\0\0\0\0", 24, [0xFF, 0xFF00, 0xFF0000, 0], (4, 4), 64);
    let err = from_dds("t", &file).unwrap_err();
    assert_eq!(err, DdsError::UnsupportedPixelFormat { flags: DDPF_RGB, bits: 24 });
    assert_eq!(err.to_string(), "unsupported DDS pixel format (flags 0x40, 24 bits)");
    let file = legacy(0, b"\0\0\0\0", 8, [0; 4], (4, 4), 64);
    assert!(matches!(from_dds("t", &file), Err(DdsError::UnsupportedPixelFormat { flags: 0, bits: 8 })));
}

#[test]
fn a_dx10_format_without_a_size_is_unsupported() {
    let mut dds = to_dds(&tex2d(Format::BC7_UNORM, 4, 4, 1));
    dds[128..132].copy_from_slice(&200u32.to_le_bytes());
    let err = from_dds("t", &dds).unwrap_err();
    assert_eq!(err, DdsError::UnsupportedFormat("DXGI 200".into()));
    assert_eq!(err.to_string(), "unsupported format DXGI 200");
}

#[test]
fn a_header_without_the_mip_flag_has_one_level() {
    let mut dds = to_dds(&tex2d(Format::R8_UNORM, 4, 4, 3));
    let flags = word(&dds, 8) & !DDSD_MIPMAPCOUNT;
    dds[8..12].copy_from_slice(&flags.to_le_bytes());
    let back = from_dds("t", &dds).unwrap();
    assert_eq!(back.levels, 1);
    assert_eq!(back.data.len(), 16);
}

#[test]
fn a_dx10_array_size_of_zero_counts_as_one() {
    let mut dds = to_dds(&tex2d(Format::BC7_UNORM, 4, 4, 1));
    dds[140..144].copy_from_slice(&0u32.to_le_bytes());
    assert_eq!(from_dds("t", &dds).unwrap().depth, 1);
}

#[test]
fn a_volume_depth_of_zero_counts_as_one() {
    let mut dds = to_dds(&texture(Format::R8_UNORM, 4, 4, 1, Dimension::Texture3D, 2));
    dds[24..28].copy_from_slice(&0u32.to_le_bytes());
    assert_eq!(from_dds("t", &dds).unwrap().depth, 1);
}
