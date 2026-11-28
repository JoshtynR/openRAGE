use super::super::tests::{files_source, sample, text_of};
use super::super::*;
use crate::texture::{Dimension, Format};

#[test]
fn an_empty_name_gets_a_placeholder_file_name() {
    assert_eq!(file_stem(""), "unnamed");
    assert_eq!(name_of_file_stem("unnamed"), "unnamed");
}

#[test]
fn file_names_are_lowercase_with_percent_codes_for_other_characters() {
    assert_eq!(file_stem("Prop_Thing-1.5+x"), "prop_thing-1.5+x");
    assert_eq!(file_stem("a b"), "a%20b");
    assert_eq!(file_stem("100%"), "100%25");
    assert_eq!(file_stem("é"), "%c3%a9");
}

#[test]
fn a_file_stem_turns_back_into_the_name() {
    assert_eq!(name_of_file_stem("a%20b"), "a b");
    assert_eq!(name_of_file_stem("%c3%a9"), "é");
    assert_eq!(name_of_file_stem("100%25"), "100%");
}

#[test]
fn percent_signs_that_are_no_codes_stay_as_they_are() {
    assert_eq!(name_of_file_stem("a%zzb"), "a%zzb");
    assert_eq!(name_of_file_stem("a%2"), "a%2");
    assert_eq!(name_of_file_stem("%"), "%");
}

#[test]
fn texture_names_are_the_same_in_any_case() {
    assert!(same_texture_name("Prop_D", "prop_d"));
    assert!(!same_texture_name("prop_d", "prop_n"));
}

#[test]
fn a_drawable_without_a_skeleton_writes_null_and_no_skel_file() {
    let mut d = sample();
    d.skeleton = None;
    for m in d.lods.iter_mut().flat_map(|l| &mut l.models) {
        m.bone = 0;
    }
    let files = export_odr(&d);
    assert!(text_of(&files, "prop_thing.odr").contains("\tSkeleton null\r\n"));
    assert!(files.iter().all(|f| !f.path.ends_with(".skel")));
}

#[test]
fn a_drawable_without_embedded_textures_writes_no_dictionary() {
    let mut d = sample();
    d.textures.clear();
    let files = export_odr(&d);
    assert!(!text_of(&files, "prop_thing.odr").contains("TextureDictionary"));
    assert!(files.iter().all(|f| !f.path.ends_with(".otd")));
}

#[test]
fn the_end_of_every_drawable_has_its_fixed_lines() {
    let files = export_odr(&sample());
    let odr = text_of(&files, "prop_thing.odr");
    assert!(odr.ends_with("\tJoints null\r\n\tLight null\r\n\tBound null\r\n}\r\n"), "{odr}");
}

#[test]
fn empty_levels_of_detail_write_only_their_distance() {
    let files = export_odr(&sample());
    let odr = text_of(&files, "prop_thing.odr");
    assert!(odr.contains("\t\tLow 9998.00000000\r\n\t\tVlow 9998.00000000\r\n\t}\r\n"), "{odr}");
}

#[test]
fn an_empty_shader_parameter_texture_is_written_as_null_and_read_back_empty() {
    let mut d = sample();
    d.shaders[0].params[0].1 = OfValue::Texture(String::new());
    let files = export_odr(&d);
    assert!(text_of(&files, "prop_thing.odr").contains("\t\t\tDiffuseSampler null\r\n"));
    let back = parse_odr(&files_source(&files), "prop_thing.odr").unwrap();
    assert_eq!(back.shaders[0].params[0].1, OfValue::Texture(String::new()));
}

#[test]
fn a_bone_without_a_name_is_written_as_unnamed() {
    let mut d = sample();
    d.skeleton.as_mut().unwrap().bones[3].name.clear();
    let files = export_odr(&d);
    assert!(text_of(&files, "prop_thing/prop_thing.skel").contains("Bone unnamed 300\r\n"));
    assert_eq!(difference(&d, &parse_odr(&files_source(&files), "prop_thing.odr").unwrap()), None);
}

#[test]
fn a_bone_without_flags_writes_a_dash() {
    let mut d = sample();
    d.skeleton.as_mut().unwrap().bones[1].flags = 0;
    let files = export_odr(&d);
    assert!(text_of(&files, "prop_thing/prop_thing.skel").contains("\t\tFlags -\r\n"));
}

#[test]
fn indices_are_written_fifteen_to_a_line() {
    let mut d = sample();
    d.lods[0].models[0].geometries[0].indices = (0..36u32).map(|i| i % 6).collect();
    let files = export_odr(&d);
    let mesh = text_of(&files, "prop_thing/prop_thing_high_0.mesh");
    let rows =
        "\t\t\t\t0 1 2 3 4 5 0 1 2 3 4 5 0 1 2\r\n\t\t\t\t3 4 5 0 1 2 3 4 5 0 1 2 3 4 5\r\n\t\t\t\t0 1 2 3 4 5\r\n";
    assert!(mesh.contains(&format!("Indices 36\r\n\t\t\t{{\r\n{rows}\t\t\t}}\r\n")), "{mesh}");
}

#[test]
fn texture_files_name_their_format_and_type() {
    let mut d = sample();
    let t = &mut d.textures[0].texture;
    t.format = Format::B8G8R8A8_UNORM;
    t.dimension = Dimension::Texture2D;
    t.data = vec![0; 64];
    let files = export_otd("pics", &d.textures);
    let otx = text_of(&files, "pics/prop_thing_d.otx");
    assert!(otx.contains("\tType Regular\r\n\tPixelFormat A8R8G8B8\r\n"), "{otx}");
    let mut cube = d.textures[0].clone();
    cube.texture =
        crate::texture::Texture { dimension: Dimension::Cube, depth: 6, data: vec![0; 64 * 6], ..cube.texture };
    let files = export_otd("pics", &[cube]);
    assert!(text_of(&files, "pics/prop_thing_d.otx").contains("\tType Cube\r\n"));
}

#[test]
fn every_pixel_format_has_an_openiv_style_name() {
    let names = [
        (Format::BC1_UNORM, "DXT1"),
        (Format::BC2_UNORM, "DXT3"),
        (Format::BC3_UNORM, "DXT5"),
        (Format::BC4_UNORM, "ATI1"),
        (Format::BC5_UNORM, "ATI2"),
        (Format::B8G8R8A8_UNORM, "A8R8G8B8"),
        (Format::B8G8R8X8_UNORM, "X8R8G8B8"),
        (Format::R8G8B8A8_UNORM, "A8B8G8R8"),
        (Format::B5G5R5A1_UNORM, "A1R5G5B5"),
        (Format::B5G6R5_UNORM, "R5G6B5"),
        (Format::A8_UNORM, "A8"),
        (Format::R8_UNORM, "L8"),
        (Format::BC7_UNORM, "BC7"),
    ];
    for (format, name) in names {
        let t = crate::texture::Texture {
            name: "t".into(),
            width: 4,
            height: 4,
            depth: 1,
            levels: 1,
            format,
            dimension: Dimension::Texture2D,
            usage: 20,
            data: vec![0; format.pitch(4, 4).unwrap().1],
        };
        let files = export_otd("x", &[OfTexture { texture: t }]);
        assert!(text_of(&files, "x/t.otx").contains(&format!("\tPixelFormat {name}\r\n")), "{name}");
    }
}

#[test]
fn a_fragment_without_children_has_no_children_block() {
    let f = OfFragment { drawable: sample(), children: Vec::new() };
    let files = export_oft(&f);
    assert!(!text_of(&files, "prop_thing.oft").contains("Children\r\n"));
    let back = parse_oft(&files_source(&files), "prop_thing.oft").unwrap();
    assert!(back.children.is_empty());
    assert_eq!(back.drawable.name, "prop_thing");
}

#[test]
fn the_children_of_a_fragment_are_named_after_it() {
    let mut child = sample();
    child.name = "wheel".into();
    child.textures.clear();
    child.skeleton = None;
    for m in child.lods.iter_mut().flat_map(|l| &mut l.models) {
        m.bone = 0;
    }
    let f = OfFragment { drawable: sample(), children: vec![(7, child)] };
    let back = parse_oft(&files_source(&export_oft(&f)), "prop_thing.oft").unwrap();
    assert_eq!(back.children[0].0, 7);
    assert_eq!(back.children[0].1.name, "prop_thing_child0");
}
