use super::support::{Mem, SYS, gen9_decl, legacy_decl};
use super::*;

#[test]
fn parameter_hashes() {
    use rage_core::hash::joaat;
    for (name, hash) in [
        ("DiffuseTex", param::DIFFUSE_TEX),
        ("DiffuseSampler", param::DIFFUSE_SAMPLER),
        ("DiffuseTex2", param::DIFFUSE_TEX2),
        ("DiffuseSampler2", param::DIFFUSE_SAMPLER2),
        ("DirtTex", param::DIRT_TEX),
        ("SpecularTex", param::SPECULAR_TEX),
        ("BumpTex", param::BUMP_TEX),
        ("DamageTexture", param::DAMAGE_TEXTURE),
        ("DirtSampler", param::DIRT_SAMPLER),
        ("SpecSampler", param::SPEC_SAMPLER),
        ("BumpSampler", param::BUMP_SAMPLER),
    ] {
        assert_eq!(joaat(name), hash, "{name}");
    }
}

#[test]
fn base_texture_by_parameter() {
    let s = |samplers: &[(u32, &str)]| Shader {
        name_hash: 0,
        textures: samplers.iter().map(|(_, n)| n.to_string()).collect(),
        samplers: samplers.iter().map(|(h, n)| (*h, n.to_string())).collect(),
    };
    // The livery in DiffuseTex2 is not the base colour.
    let paint = s(&[
        (param::DIFFUSE_TEX, "vehicle_generic_smallspecmap"),
        (param::DIFFUSE_TEX2, "ambulance_sign_1"),
        (param::DIRT_TEX, "vehicle_genericmud_car"),
    ]);
    // Not paint: DiffuseTex is the base colour.
    assert_eq!(paint.base_texture(), Some("vehicle_generic_smallspecmap"));
    assert_eq!(paint.overlay_texture(), Some("ambulance_sign_1"));
    // Paint: the placeholder in DiffuseTex is no colour texture.
    let paint = Shader { name_hash: rage_core::hash::joaat("vehicle_paint3"), ..paint };
    assert_eq!(paint.base_texture(), None);
    assert_eq!(paint.overlay_texture(), Some("ambulance_sign_1"));
    // Without DiffuseTex, a texture bound only to DiffuseTex2 is skipped.
    let livery_only = s(&[(param::DIFFUSE_TEX2, "airbus_sign_1"), (0, "airbus_body")]);
    assert_eq!(livery_only.base_texture(), Some("airbus_body"));
    // Unknown parameters: by name.
    let unknown = s(&[(0, "plate01_n"), (0, "plate01")]);
    assert_eq!(unknown.base_texture(), Some("plate01"));
    // RDR2 palette shaders: the shade in lyr0DiffuseTex, not the palette.
    let pal = s(&[
        (param::TINT_PALETTE_TEX, "w_repeater_cloth_strap01_pal"),
        (param::LYR0_DIFFUSE_TEX, "w_repeater_cloth_strap01_ab"),
    ]);
    assert_eq!(pal.base_texture(), Some("w_repeater_cloth_strap01_ab"));
}

#[test]
fn half_floats() {
    let h = |bits: u16| Encoding::Half2.decode(&bits.to_le_bytes())[0];
    assert_eq!(h(0x3C00), 1.0);
    assert_eq!(h(0xC000), -2.0);
    assert_eq!(h(0x0000), 0.0);
    assert!((h(0x3555) - 0.333_25).abs() < 1e-4);
    // A short slice must not panic.
    assert_eq!(Encoding::Float4.decode(&[0, 0, 0x80, 0x3F]), [1.0, 0.0, 0.0, 0.0]);
}

#[test]
fn packed_normals() {
    let v: u32 = 511 | ((1024 - 511) << 20);
    let n = Encoding::R10G10B10A2.decode(&v.to_le_bytes());
    assert_eq!([n[0], n[1], n[2]], [1.0, 0.0, -1.0]);
}

/// A resource holding only a declaration, to test layouts.
fn layout_of(slots: &[(usize, u32, u8)]) -> VertexLayout {
    let mut m = Mem::new();
    let decl = gen9_decl(&mut m, slots);
    gen9_layout(&m.res(159), decl, 32).unwrap()
}

#[test]
fn enhanced_declarations_name_their_attributes() {
    let l = layout_of(&[(0, 0, 6), (4, 12, 24), (24, 16, 28), (28, 20, 34), (29, 24, 16), (16, 28, 28), (20, 32, 30)]);
    assert_eq!(l.stride, 32);
    assert!(!l.streamed);
    assert_eq!(l.position, Some((0, Encoding::Float3)));
    assert_eq!(l.normal, Some((12, Encoding::R10G10B10A2)));
    assert_eq!(l.color, Some((16, Encoding::Unorm8x4)));
    assert_eq!(l.uv, Some((20, Encoding::Half2)));
    assert_eq!(l.uv1, Some((24, Encoding::Float2)));
    assert_eq!(l.weights, Some((28, Encoding::Unorm8x4)));
    assert_eq!(l.indices, Some((32, Encoding::Uint8x4)));
}

#[test]
fn enhanced_declarations_know_more_formats() {
    let l = layout_of(&[(0, 4, 2), (4, 8, 10), (24, 0, 6)]);
    assert_eq!(l.position, Some((4, Encoding::Float4)));
    assert_eq!(l.normal, Some((8, Encoding::Half4)));
    assert_eq!(l.color, Some((0, Encoding::Float3)));
}

#[test]
fn enhanced_slots_without_a_type_or_with_an_unknown_one_are_skipped() {
    let l = layout_of(&[(0, 0, 6), (4, 12, 99), (28, 20, 0)]);
    assert_eq!(l.position, Some((0, Encoding::Float3)));
    assert!(l.normal.is_none() && l.uv.is_none());
}

#[test]
fn a_declaration_out_of_the_resource_is_an_error() {
    let m = Mem::new();
    assert!(matches!(gen9_layout(&m.res(159), SYS + 0x1000, 16), Err(ResourceError::OutOfBounds { .. })));
}

#[test]
fn legacy_declarations_stack_their_components() {
    let mut m = Mem::new();
    // position float3, weights unorm, indices ubyte4, normal float3, colour unorm, (5: float4), uv half2, uv1 float2
    let kinds = [6u64, 9, 8, 6, 9, 7, 1, 5];
    let types = kinds.iter().enumerate().fold(0u64, |acc, (k, t)| acc | t << (k * 4));
    let decl = legacy_decl(&mut m, 0xFF, types);
    let l = legacy_layout(&m.res(165), decl, 64).unwrap();
    assert_eq!(l.stride, 64);
    assert_eq!(l.position, Some((0, Encoding::Float3)));
    assert_eq!(l.weights, Some((12, Encoding::Unorm8x4)));
    assert_eq!(l.indices, Some((16, Encoding::Uint8x4)));
    assert_eq!(l.normal, Some((20, Encoding::Float3)));
    assert_eq!(l.color, Some((32, Encoding::Unorm8x4)));
    assert_eq!(l.uv, Some((52, Encoding::Half2)));
    assert_eq!(l.uv1, Some((56, Encoding::Float2)));
}

#[test]
fn legacy_components_without_an_encoding_still_take_room() {
    let mut m = Mem::new();
    // position float3, a single float (no encoding), snorm normal... at k = 3, uv half4 at k = 6 is not offered.
    let types = 6u64 | 2 << 4 | 10 << 12;
    let decl = legacy_decl(&mut m, 0b1011, types);
    let l = legacy_layout(&m.res(165), decl, 20).unwrap();
    assert_eq!(l.position, Some((0, Encoding::Float3)));
    assert!(l.weights.is_none(), "a single float has no encoding");
    assert_eq!(l.normal, Some((16, Encoding::Snorm8x4)), "after the float3 and the float");
}

#[test]
fn legacy_declarations_skip_components_that_are_not_set() {
    let mut m = Mem::new();
    let decl = legacy_decl(&mut m, 0b1, 6 | 0xF << 4);
    let l = legacy_layout(&m.res(165), decl, 12).unwrap();
    assert!(l.position.is_some());
    assert!(l.weights.is_none(), "type 15 of a component that is not set is not looked at");
}

#[test]
fn an_unknown_legacy_component_type_is_an_error() {
    let mut m = Mem::new();
    let decl = legacy_decl(&mut m, 0b1, 4);
    let err = legacy_layout(&m.res(165), decl, 12).unwrap_err();
    assert_eq!(err.to_string(), "unknown vertex component type 4");
}

#[test]
fn encodings_decode_their_values() {
    let f = |v: &[f32]| -> Vec<u8> { v.iter().flat_map(|x| x.to_le_bytes()).collect() };
    assert_eq!(Encoding::Float2.decode(&f(&[1.0, 2.0])), [1.0, 2.0, 0.0, 0.0]);
    assert_eq!(Encoding::Float3.decode(&f(&[1.0, 2.0, 3.0])), [1.0, 2.0, 3.0, 0.0]);
    assert_eq!(Encoding::Float4.decode(&f(&[1.0, 2.0, 3.0, 4.0])), [1.0, 2.0, 3.0, 4.0]);
    assert_eq!(Encoding::Half4.decode(&[0, 0x3C, 0, 0x40, 0, 0xC0, 0, 0]), [1.0, 2.0, -2.0, 0.0]);
    assert_eq!(Encoding::Half2.decode(&[0, 0x3C, 0, 0x40]), [1.0, 2.0, 0.0, 0.0]);
    assert_eq!(Encoding::Unorm8x4.decode(&[0, 255, 51, 255]), [0.0, 1.0, 0.2, 1.0]);
    assert_eq!(Encoding::Uint8x4.decode(&[0, 1, 200, 255]), [0.0, 1.0, 200.0, 255.0]);
    assert_eq!(Encoding::Snorm8x4.decode(&[127, 0x80, 0, 0x81]), [1.0, -1.0, 0.0, -1.0]);
}

#[test]
fn ten_bit_normals_decode_both_ways() {
    let v: u32 = 0x3FF | 512 << 20 | 3 << 30;
    let signed = Encoding::R10G10B10A2.decode(&v.to_le_bytes());
    assert_eq!(signed[0], -1.0 / 511.0);
    assert_eq!(signed[1], 0.0);
    assert_eq!(signed[2], -1.0);
    assert_eq!(signed[3], 1.0);
    let unsigned = Encoding::R10G10B10A2Unorm.decode(&0xFFFF_FFFFu32.to_le_bytes());
    assert_eq!(unsigned, [1.0, 1.0, 1.0, 1.0]);
    assert_eq!(Encoding::R10G10B10A2Unorm.decode(&[0; 4]), [-1.0, -1.0, -1.0, 0.0]);
}

#[test]
fn every_encoding_has_a_size() {
    let sizes = [
        (Encoding::Float2, 8),
        (Encoding::Float3, 12),
        (Encoding::Float4, 16),
        (Encoding::Half2, 4),
        (Encoding::Half4, 8),
        (Encoding::Unorm8x4, 4),
        (Encoding::Snorm8x4, 4),
        (Encoding::Uint8x4, 4),
        (Encoding::R10G10B10A2, 4),
        (Encoding::R10G10B10A2Unorm, 4),
    ];
    for (e, n) in sizes {
        assert_eq!(e.size(), n, "{e:?}");
    }
}
