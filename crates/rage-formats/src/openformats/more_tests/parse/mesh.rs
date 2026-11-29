use super::super::super::*;
use super::support::*;

#[test]
fn a_hand_written_drawable_is_read() {
    let d = parse_with(&odr(LODS), MESH).unwrap();
    assert_eq!(d.name, "x");
    assert_eq!((d.center, d.radius, d.aabb_min, d.aabb_max), ([1.0, 2.0, 3.0], 4.5, [-1.0; 3], [1.0; 3]));
    assert_eq!(d.lods[0].distance, 25.0);
    assert_eq!(d.lods[1].distance, 9998.0);
    let m = &d.lods[0].models[0];
    assert_eq!((m.bone, m.skinned, m.bone_count, m.mask), (3, false, 0, 255));
    assert_eq!(m.bounds, [([0.0; 3], [1.0; 3])]);
    let g = &m.geometries[0];
    assert_eq!((g.shader, g.indices.as_slice(), g.vertex_count()), (2, &[0, 1, 2][..], 3));
    assert_eq!(g.attribute(component::TEXCOORD0).unwrap()[1], [1.0, 0.0, 0.0, 0.0]);
    assert_eq!(g.attribute(component::COLOUR0).unwrap()[0], [255.0; 4]);
}

#[test]
fn a_missing_file_is_reported_by_the_source() {
    let err = parse_odr(&source(&[]), "x.odr").unwrap_err().to_string();
    assert_eq!(err, "no file x.odr");
}

#[test]
fn a_file_that_is_no_openformats_text_names_itself() {
    let err = match parse_odr(&source(&[("x.odr", "nonsense")]), "x.odr") {
        Err(e) => e.to_string(),
        Ok(_) => panic!("expected an error"),
    };
    assert_eq!(err, "x.odr: the file does not start with a Version line");
}

#[test]
fn a_drawable_needs_a_lod_group() {
    assert_eq!(error_with(&odr("\tSkeleton null\n"), MESH), "x.odr: no LodGroup");
}

#[test]
fn bounds_and_distances_must_be_numbers() {
    let bad = |from: &str, to: &str| error_with(&odr(&LODS.replace(from, to)), MESH);
    assert_eq!(bad("Radius 4.5", "Radius abc"), "x.odr: line 6: abc is not a number");
    assert_eq!(bad("Center 1 2 3", "Center 1 2"), "x.odr: line 5: Center needs three numbers");
    assert_eq!(bad("High 25", "High far"), "x.odr: line 9: far is not a number");
}

#[test]
fn bounds_default_to_zero_when_absent() {
    let lods = "\tLodGroup\n\t{\n\t\tHigh\n\t\t{\n\t\t\tm.mesh\n\t\t}\n\t}\n";
    let d = parse_with(&odr(lods), MESH).unwrap();
    assert_eq!((d.center, d.radius, d.aabb_min, d.lods[0].distance), ([0.0; 3], 0.0, [0.0; 3], 9998.0));
    assert_eq!(d.lods[0].models[0].bone, 0);
}

#[test]
fn placeholder_models_in_a_level_are_skipped() {
    let lods = LODS.replace("\t\t\tm.mesh 3\n", "\t\t\tnone\n\t\t\tNULL 2\n\t\t\tm.mesh 1\n");
    let d = parse_with(&odr(&lods), MESH).unwrap();
    assert_eq!(d.lods[0].models.len(), 1);
    assert_eq!(d.lods[0].models[0].bone, 1);
}

#[test]
fn a_bad_bone_index_names_its_line() {
    let lods = LODS.replace("m.mesh 3", "m.mesh zz");
    assert_eq!(error_with(&odr(&lods), MESH), "x.odr: line 11: bad bone index zz");
}

#[test]
fn a_missing_mesh_file_is_reported() {
    let err = parse_odr(&source(&[("x.odr", &odr(LODS))]), "x.odr").unwrap_err().to_string();
    assert_eq!(err, "x.odr: no file m.mesh");
}

#[test]
fn shader_parameters_are_textures_or_numbers() {
    let shaders = "\tShaders\n\t{\n\t\tnormal_spec.sps\n\t\t{\n\t\t\tDiffuseSampler pack\\\\a.dds\n\t\t\tBumpSampler null\n\t\t\tSpecSampler *NULL*\n\t\t\tBumpiness 1.5\n\t\t\thash_00000001 1 2\n\t\t\thash_00000002 some words\n\t\t\tDetailSampler 5\n\t\t}\n\t}\n";
    let d = parse_with(&odr(&format!("{shaders}{LODS}")), MESH).unwrap();
    let s = &d.shaders[0];
    assert_eq!(s.name, "normal_spec");
    assert_eq!(s.texture("diffusesampler"), Some("pack\\\\a.dds"));
    assert_eq!(s.texture("BumpSampler"), Some(""));
    assert_eq!(s.texture("SpecSampler"), Some(""));
    assert_eq!(s.params[3].1, OfValue::Floats(vec![1.5]));
    assert_eq!(s.params[4].1, OfValue::Floats(vec![1.0, 2.0]));
    assert_eq!(s.params[5].1, OfValue::Texture("some words".into()));
    assert_eq!(s.params[6].1, OfValue::Texture("5".into()), "a texture parameter stays a texture whatever its text");
    assert_eq!(s.textures().count(), 5);
}

#[test]
fn an_uppercase_sps_extension_is_stripped() {
    let shaders = "\tShaders\n\t{\n\t\tdecal.SPS\n\t\t{\n\t\t}\n\t}\n";
    let d = parse_with(&odr(&format!("{shaders}{LODS}")), MESH).unwrap();
    assert_eq!(d.shaders[0].name, "decal");
}

#[test]
fn a_mesh_needs_geometries_with_their_parts() {
    assert_eq!(mesh_error(|m| m.replace("Geometries", "Other")), "m.mesh: no Geometries");
    assert_eq!(mesh_error(|m| m.replace("ShaderIndex 2", "Shader 2")), "m.mesh: line 17: no ShaderIndex");
    assert_eq!(
        mesh_error(|m| m.replace("VertexDeclaration N209731BE", "Decl x")),
        "m.mesh: line 17: no VertexDeclaration"
    );
    assert_eq!(mesh_error(|m| m.replace("Indices 3", "Idx 3")), "m.mesh: line 17: no Indices");
    assert_eq!(mesh_error(|m| m.replace("Vertices 3", "Verts 3")), "m.mesh: line 17: no Vertices");
}

#[test]
fn an_unknown_declaration_names_its_code() {
    let msg = mesh_error(|m| m.replace("N209731BE", "Qzz"));
    assert_eq!(msg, "m.mesh: line 21: vertex declaration Qzz is not known");
}

#[test]
fn a_declaration_without_a_code_needs_a_value() {
    let msg = mesh_error(|m| m.replace("VertexDeclaration N209731BE", "VertexDeclaration"));
    assert_eq!(msg, "m.mesh: line 21: VertexDeclaration needs a value");
}

#[test]
fn vertex_rows_must_match_the_declaration() {
    let msg = mesh_error(|m| m.replacen(" / 0 0 1", "", 1));
    assert_eq!(msg, "m.mesh: line 28: 3 vertex components, the declaration has 4");
    let msg = mesh_error(|m| m.replacen("0 0 0 / 0 0 1", "0 0 / 0 0 1", 1));
    assert_eq!(msg, "m.mesh: line 28: component 1 has 2 numbers, not 3");
    let msg = mesh_error(|m| m.replacen("1 0 0 / 0 0 1", "1 x 0 / 0 0 1", 1));
    assert_eq!(msg, "m.mesh: line 29: x is not a number");
}

#[test]
fn indices_must_be_numbers_inside_the_vertices_and_whole_triangles() {
    assert_eq!(mesh_error(|m| m.replace("\t\t\t\t0 1 2\n", "\t\t\t\t0 1 q\n")), "m.mesh: line 24: q is not an index");
    assert_eq!(
        mesh_error(|m| m.replace("\t\t\t\t0 1 2\n", "\t\t\t\t0 1 3\n")),
        "m.mesh: line 22: index 3 with 3 vertices"
    );
    assert_eq!(
        mesh_error(|m| m.replace("\t\t\t\t0 1 2\n", "\t\t\t\t0 1 2 0\n")),
        "m.mesh: line 22: 4 indices are not whole triangles"
    );
}

#[test]
fn a_bounds_box_needs_both_corners() {
    let msg = mesh_error(|m| m.replace("\t\t\tMax 1 1 1\n", ""));
    assert_eq!(msg, "m.mesh: line 9: Aabb without Max");
}

#[test]
fn model_flags_are_read() {
    let mesh = MESH
        .replace("Skinned False", "Skinned true")
        .replace("BoneCount 0", "BoneCount 7")
        .replace("Mask 255", "Mask 3");
    let d = parse_with(&odr(LODS), &mesh).unwrap();
    let m = &d.lods[0].models[0];
    assert_eq!((m.skinned, m.bone_count, m.mask), (true, 7, 3));
    let bare = MESH.replace("\tSkinned False\n\tBoneCount 0\n\tMask 255\n", "");
    let m = &parse_with(&odr(LODS), &bare).unwrap().lods[0].models[0];
    assert_eq!((m.skinned, m.bone_count, m.mask), (false, 0, 255));
}
