use super::super::*;

fn encode(width: u32, height: u32, color: ::png::ColorType, depth: ::png::BitDepth, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = ::png::Encoder::new(&mut out, width, height);
    encoder.set_color(color);
    encoder.set_depth(depth);
    encoder.write_header().unwrap().write_image_data(data).unwrap();
    out
}

#[test]
fn an_rgba_png_keeps_its_pixels() {
    let data = [1, 2, 3, 4, 5, 6, 7, 8];
    let png = encode(2, 1, ::png::ColorType::Rgba, ::png::BitDepth::Eight, &data);
    assert_eq!(decode_png(&png).unwrap(), (2, 1, data.to_vec()));
}

#[test]
fn an_rgb_png_gets_an_opaque_alpha() {
    let png = encode(2, 1, ::png::ColorType::Rgb, ::png::BitDepth::Eight, &[1, 2, 3, 4, 5, 6]);
    assert_eq!(decode_png(&png).unwrap(), (2, 1, vec![1, 2, 3, 255, 4, 5, 6, 255]));
}

#[test]
fn a_grey_png_becomes_grey_rgba() {
    let png = encode(2, 1, ::png::ColorType::Grayscale, ::png::BitDepth::Eight, &[10, 200]);
    assert_eq!(decode_png(&png).unwrap(), (2, 1, vec![10, 10, 10, 255, 200, 200, 200, 255]));
    let with_alpha = encode(1, 1, ::png::ColorType::GrayscaleAlpha, ::png::BitDepth::Eight, &[10, 99]);
    assert_eq!(decode_png(&with_alpha).unwrap(), (1, 1, vec![10, 10, 10, 99]));
}

#[test]
fn sixteen_bit_samples_are_cut_to_eight() {
    let png = encode(
        1,
        1,
        ::png::ColorType::Rgba,
        ::png::BitDepth::Sixteen,
        &[0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0],
    );
    assert_eq!(decode_png(&png).unwrap(), (1, 1, vec![0x12, 0x56, 0x9A, 0xDE]));
}

#[test]
fn a_palette_png_is_expanded() {
    let mut out = Vec::new();
    let mut encoder = ::png::Encoder::new(&mut out, 2, 1);
    encoder.set_color(::png::ColorType::Indexed);
    encoder.set_depth(::png::BitDepth::Eight);
    encoder.set_palette(vec![255, 0, 0, 0, 255, 0]);
    encoder.write_header().unwrap().write_image_data(&[1, 0]).unwrap();
    assert_eq!(decode_png(&out).unwrap(), (2, 1, vec![0, 255, 0, 255, 255, 0, 0, 255]));
}

#[test]
fn bytes_that_are_no_png_are_an_error() {
    assert_eq!(decode_png(b"definitely not a picture").unwrap_err().to_string(), "not a PNG");
    assert!(decode_png(&[]).is_err());
}

#[test]
fn a_truncated_png_is_an_error() {
    let png = encode(4, 4, ::png::ColorType::Rgba, ::png::BitDepth::Eight, &[7; 64]);
    assert!(decode_png(&png[..png.len() - 20]).is_err());
}
