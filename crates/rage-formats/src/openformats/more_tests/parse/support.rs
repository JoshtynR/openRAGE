use std::collections::HashMap;

use rage_resource::ResourceError;

use super::super::super::*;

/// A source over text files given as (path, contents); lines may end in `\n` only.
pub(super) fn source(files: &[(&str, &str)]) -> impl Fn(&str) -> Result<Vec<u8>, ResourceError> + use<> {
    let map: HashMap<String, Vec<u8>> = files.iter().map(|(p, t)| ((*p).to_owned(), t.as_bytes().to_vec())).collect();
    move |p: &str| map.get(p).cloned().ok_or_else(|| ResourceError::Format(format!("no file {p}")))
}

pub(super) const MESH: &str = "Version 165 32
{
\tLocked False
\tSkinned False
\tBoneCount 0
\tMask 255
\tBounds
\t{
\t\tAabb
\t\t{
\t\t\tMin 0 0 0
\t\t\tMax 1 1 1
\t\t}
\t}
\tGeometries
\t{
\t\tGeometry
\t\t{
\t\t\tShaderIndex 2
\t\t\tFlags -
\t\t\tVertexDeclaration N209731BE
\t\t\tIndices 3
\t\t\t{
\t\t\t\t0 1 2
\t\t\t}
\t\t\tVertices 3
\t\t\t{
\t\t\t\t0 0 0 / 0 0 1 / 255 255 255 255 / 0 0
\t\t\t\t1 0 0 / 0 0 1 / 255 255 255 255 / 1 0
\t\t\t\t0 1 0 / 0 0 1 / 255 255 255 255 / 0 1
\t\t\t}
\t\t}
\t}
}
";

pub(super) fn odr(body: &str) -> String {
    format!("Version 165 32\n{{\n{body}}}\n")
}

pub(super) const LODS: &str = "\tLodGroup\n\t{\n\t\tCenter 1 2 3\n\t\tRadius 4.5\n\t\tAABBMin -1 -1 -1\n\t\tAABBMax 1 1 1\n\t\tHigh 25\n\t\t{\n\t\t\tm.mesh 3\n\t\t}\n\t}\n";

pub(super) fn parse_with(odr_text: &str, mesh: &str) -> Result<OfDrawable, ResourceError> {
    parse_odr(&source(&[("x.odr", odr_text), ("m.mesh", mesh)]), "x.odr")
}

pub(super) fn error_with(odr_text: &str, mesh: &str) -> String {
    match parse_with(odr_text, mesh) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("expected an error"),
    }
}

/// The error of an edited mesh, without the drawable file's own name in front.
pub(super) fn mesh_error(edit: impl Fn(&str) -> String) -> String {
    let msg = error_with(&odr(LODS), &edit(MESH));
    msg.strip_prefix("x.odr: ").expect("the drawable's file is named first").to_owned()
}
