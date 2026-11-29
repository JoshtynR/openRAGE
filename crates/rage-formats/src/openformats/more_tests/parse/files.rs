use rage_resource::ResourceError;

use super::super::super::tests::{files_source, sample, text_of};
use super::super::super::*;
use super::support::*;

const SKEL: &str = "Version 165 30
{
\tDataCRC 42
\tNumBones 3
\tBone root 0
\t{
\t\tMirrorBoneId 9
\t\tFlags ROT_X trans_z BOGUS
\t\tRotationQuaternion 0 0 0 1
\t\tLocalOffset 1 2 3
\t\tScale 2 2 2
\t\tChildren 2
\t\t{
\t\t\tBone arm 100
\t\t\t{
\t\t\t}
\t\t\tBone leg 200
\t\t\t{
\t\t\t}
\t\t}
\t}
}
";

fn with_skeleton(skel: &str) -> Result<OfDrawable, ResourceError> {
    let body = format!("\tSkeleton s.skel\n{LODS}");
    parse_odr(&source(&[("x.odr", &odr(&body)), ("m.mesh", MESH), ("s.skel", skel)]), "x.odr")
}

#[test]
fn a_skeleton_file_gives_bones_with_parents_flags_and_defaults() {
    let s = with_skeleton(SKEL).unwrap().skeleton.unwrap();
    assert_eq!(s.crc, 42);
    let rows: Vec<_> = s.bones.iter().map(|b| (b.name.as_str(), b.tag, b.mirror, b.parent, b.flags)).collect();
    assert_eq!(rows, [("root", 0, 9, -1, 0x41), ("arm", 100, 100, 0, 0), ("leg", 200, 200, 0, 0)]);
    assert_eq!((s.bones[0].translation, s.bones[0].scale), ([1.0, 2.0, 3.0], [2.0; 3]));
    assert_eq!(
        (s.bones[1].rotation, s.bones[1].scale, s.bones[1].translation),
        ([0.0, 0.0, 0.0, 1.0], [1.0; 3], [0.0; 3])
    );
}

#[test]
fn skeleton_errors_name_the_file_and_line() {
    let err = |skel: &str| match with_skeleton(skel) {
        Err(e) => e.to_string().strip_prefix("x.odr: ").expect("the drawable's file is named first").to_owned(),
        Ok(_) => panic!("expected an error"),
    };
    assert_eq!(err(&SKEL.replace("Bone root 0", "Bone root x")), "s.skel: line 5: bad tag");
    assert_eq!(err(&SKEL.replace("Bone root 0", "Bone")), "s.skel: line 5: Bone needs a value");
    assert_eq!(
        err(&SKEL.replace("RotationQuaternion 0 0 0 1", "RotationQuaternion 0 0 1")),
        "s.skel: line 9: RotationQuaternion needs 4 numbers"
    );
    assert_eq!(
        err(&SKEL.replace("LocalOffset 1 2 3", "LocalOffset 1 2")),
        "s.skel: line 10: LocalOffset needs 3 numbers"
    );
    assert_eq!(err(&SKEL.replace("DataCRC 42", "DataCRC x")), "s.skel: line 3: x is not a whole number");
}

#[test]
fn a_missing_skeleton_file_is_reported() {
    let err = parse_odr(&source(&[("x.odr", &odr(&format!("\tSkeleton s.skel\n{LODS}")))]), "x.odr");
    assert_eq!(err.err().unwrap().to_string(), "x.odr: no file s.skel");
}

#[test]
fn a_skeleton_of_null_means_none() {
    let d = parse_with(&odr(&format!("\tSkeleton null\n{LODS}")), MESH).unwrap();
    assert!(d.skeleton.is_none());
}

fn fragment_text(children: &str) -> String {
    let drawable = LODS.lines().map(|l| format!("\t{l}\n")).collect::<String>();
    format!("Version 162 30\n{{\n\tDrawable\n\t{{\n{drawable}\t}}\n{children}}}\n")
}

fn fragment_error(children: &str) -> String {
    match parse_oft(&source(&[("f.oft", &fragment_text(children)), ("m.mesh", MESH)]), "f.oft") {
        Err(e) => e.to_string(),
        Ok(_) => panic!("expected an error"),
    }
}

#[test]
fn a_fragment_needs_its_drawable_block() {
    let err = parse_oft(&source(&[("f.oft", "Version 162 30\n{\n}\n")]), "f.oft").err().unwrap();
    assert_eq!(err.to_string(), "f.oft: no Drawable block");
}

#[test]
fn a_fragment_child_needs_a_bone_tag_and_a_drawable() {
    assert_eq!(fragment_error("\tChildren\n\t{\n\t\tChild\n\t\t{\n\t\t}\n\t}\n"), "f.oft: a Child without BoneTag");
    assert_eq!(
        fragment_error("\tChildren\n\t{\n\t\tChild\n\t\t{\n\t\t\tBoneTag 5\n\t\t}\n\t}\n"),
        "f.oft: a Child without Drawable"
    );
    assert_eq!(
        fragment_error(
            "\tChildren\n\t{\n\t\tChild\n\t\t{\n\t\t\tBoneTag q\n\t\t\tDrawable\n\t\t\t{\n\t\t\t}\n\t\t}\n\t}\n"
        ),
        "f.oft: line 21: q is not a whole number"
    );
}

#[test]
fn a_dictionary_lists_only_odr_entries() {
    let odd = "Version 165 32\n{\n\td\\\\a.odr\n\tnotes.txt\n\td\\\\B.ODR\n}\n";
    let src = source(&[("d.odd", odd), ("d/a.odr", &odr(LODS)), ("d/B.ODR", &odr(LODS)), ("d/m.mesh", MESH)]);
    let drawables = parse_odd(&src, "d.odd").unwrap();
    assert_eq!(drawables.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["a", "B"]);
}

#[test]
fn a_dictionary_entry_that_cannot_be_read_is_an_error() {
    let src = source(&[("d.odd", "Version 165 32\n{\n\tgone.odr\n}\n")]);
    assert_eq!(parse_odd(&src, "d.odd").err().unwrap().to_string(), "no file gone.odr");
}

fn texture_set() -> Vec<ExportedFile> {
    export_otd("t", &sample().textures)
}

fn edited(files: &[ExportedFile], path: &str, f: impl Fn(&str) -> String) -> Vec<ExportedFile> {
    files
        .iter()
        .map(|x| {
            let data =
                if x.path == path { f(std::str::from_utf8(&x.data).unwrap()).into_bytes() } else { x.data.clone() };
            ExportedFile { path: x.path.clone(), data }
        })
        .collect()
}

#[test]
fn a_texture_dictionary_takes_its_usage_from_the_otx() {
    let files = edited(&texture_set(), "t/prop_thing_d.otx", |t| t.replace("Usage DIFFUSE", "Usage normal"));
    let back = parse_otd(&files_source(&files), "t.otd").unwrap();
    assert_eq!(back[0].texture.usage, 22);
    let files = edited(&texture_set(), "t/prop_thing_d.otx", |t| t.replace("Usage DIFFUSE", "Usage USAGE_77"));
    assert_eq!(parse_otd(&files_source(&files), "t.otd").unwrap()[0].texture.usage, 77);
    let files = edited(&texture_set(), "t/prop_thing_d.otx", |t| t.replace("Usage DIFFUSE", "Usage Mystery"));
    assert_eq!(parse_otd(&files_source(&files), "t.otd").unwrap()[0].texture.usage, 0);
    let files = edited(&texture_set(), "t/prop_thing_d.otx", |t| t.replace("Usage DIFFUSE\r\n", ""));
    assert_eq!(parse_otd(&files_source(&files), "t.otd").unwrap()[0].texture.usage, 0);
}

#[test]
fn a_texture_without_an_image_line_is_an_error() {
    let files = edited(&texture_set(), "t/prop_thing_d.otx", |t| t.replace("Image", "Picture"));
    let err = parse_otd(&files_source(&files), "t.otd").err().unwrap().to_string();
    assert_eq!(err, "t/prop_thing_d.otx: no Image");
}

#[test]
fn an_image_that_is_no_dds_names_the_file() {
    let mut files = texture_set();
    let dds = files.iter_mut().find(|f| f.path.ends_with(".dds")).unwrap();
    dds.data[0] = b'X';
    let err = parse_otd(&files_source(&files), "t.otd").err().unwrap().to_string();
    assert_eq!(err, "t/prop_thing_d.dds: not a DDS file");
}

#[test]
fn a_texture_takes_its_name_from_its_file_name() {
    let files = texture_set();
    let back = parse_otd(&files_source(&files), "t.otd").unwrap();
    assert_eq!(back[0].texture.name, "prop_thing_d");
    assert_eq!(text_of(&files, "t.otd"), "Version 13 30\r\n{\r\n\tt\\prop_thing_d.otx\r\n}\r\n");
}
