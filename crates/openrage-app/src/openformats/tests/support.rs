use super::super::*;
use rage_formats::openformats::{OfBone, OfLod, OfModel, OfShader, OfSkeleton, OfTexture, OfValue, VertexDecl};
use rage_formats::texture::{Dimension, Format};

pub(super) fn shader(name: &str, params: Vec<(&str, OfValue)>) -> OfShader {
    OfShader { name: name.into(), params: params.into_iter().map(|(n, v)| (n.to_string(), v)).collect() }
}

pub(super) fn texture_value(name: &str) -> OfValue {
    OfValue::Texture(name.into())
}

pub(super) fn bone(name: &str, tag: u16) -> OfBone {
    OfBone { name: name.into(), tag, parent: -1, ..OfBone::default() }
}

pub(super) fn of_skeleton(bones: Vec<OfBone>) -> OfSkeleton {
    OfSkeleton { crc: 0, bones }
}

pub(super) fn drawable_with(shaders: Vec<OfShader>, skeleton: Option<OfSkeleton>) -> OfDrawable {
    OfDrawable { name: "d".into(), shaders, skeleton, ..OfDrawable::default() }
}

pub(super) fn decl() -> VertexDecl {
    VertexDecl { flags: 0x0059, types: of::DEFAULT_TYPES }
}

/// A geometry with a position per vertex and nothing else, then the given components.
pub(super) fn geometry(shader: u16, positions: &[[f32; 3]], extra: Vec<(usize, Vec<[f32; 4]>)>) -> OfGeometry {
    let mut attributes = vec![(component::POSITION, positions.iter().map(|p| [p[0], p[1], p[2], 0.0]).collect())];
    attributes.extend(extra);
    let indices = (0..positions.len() as u32).collect();
    OfGeometry { shader, decl: decl(), indices, attributes }
}

pub(super) fn triangle(shader: u16) -> OfGeometry {
    geometry(shader, &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], Vec::new())
}

pub(super) fn lod(bone: u8, geometries: Vec<OfGeometry>) -> OfLod {
    OfLod { models: vec![OfModel { bone, geometries, ..OfModel::default() }], ..OfLod::default() }
}

pub(super) fn of_texture(name: &str, fill: u8) -> OfTexture {
    OfTexture { texture: texture(name, fill) }
}

pub(super) fn texture(name: &str, fill: u8) -> Texture {
    let t = Texture {
        name: name.into(),
        width: 4,
        height: 4,
        depth: 1,
        levels: 1,
        format: Format::B8G8R8A8_UNORM,
        dimension: Dimension::Texture2D,
        usage: 0,
        data: Vec::new(),
    };
    let size = t.expected_size().unwrap();
    Texture { data: vec![fill; size], ..t }
}

pub(super) fn no_bones(_: usize) -> Option<usize> {
    None
}
