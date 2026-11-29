use super::super::{ModelError, parse};
use super::support::*;

fn bad(msg: &str) -> ModelError {
    ModelError::Bad(msg.into())
}

fn error_after(edit: impl Fn(&mut Vec<u8>, &mut Vec<u8>)) -> ModelError {
    let (mut s, mut g) = resource();
    edit(&mut s, &mut g);
    parse(&s, &g).unwrap_err()
}

#[test]
fn a_pointer_to_nowhere_is_named() {
    let err = error_after(|s, _| put(s, 80, &[0; 8]));
    assert_eq!(err, ModelError::NotAModel);
    let err = error_after(|s, _| put(s, GEOMETRIES, &[0; 8]));
    assert_eq!(err, bad("a pointer that leads nowhere"));
}

#[test]
fn a_structure_running_past_the_resource_is_named() {
    let err = error_after(|s, _| sys_pointer(s, GEOMETRIES, 0x8F0));
    assert_eq!(err, bad("a structure outside the resource"));
}

#[test]
fn the_number_of_models_must_be_plausible() {
    for count in [0u16, 257] {
        let err = error_after(|s, _| put(s, LOD + 8, &count.to_le_bytes()));
        assert_eq!(err, bad("an impossible number of models"), "{count}");
    }
}

#[test]
fn the_number_of_geometries_must_be_plausible() {
    for count in [0u16, 1025] {
        let err = error_after(|s, _| put(s, MODEL + 16, &count.to_le_bytes()));
        assert_eq!(err, bad("an impossible number of geometries"), "{count}");
    }
}

#[test]
fn more_geometries_in_all_than_a_drawable_may_have_are_refused() {
    let err = error_after(|s, _| {
        s.resize(0x4000, 0);
        let models = 2u16;
        put(s, LOD + 8, &models.to_le_bytes());
        s[MODELS + 8..MODELS + 16].copy_from_slice(&[0; 8]);
        sys_pointer(s, MODELS + 8, MODEL);
        put(s, MODEL + 16, &1024u16.to_le_bytes());
        sys_pointer(s, MODEL + 8, 0x1000);
        for i in 0..1024 {
            sys_pointer(s, 0x1000 + i * 8, GEOMETRY);
        }
    });
    assert_eq!(err, bad("an impossible number of geometries"));
}

#[test]
fn a_geometry_is_read_once_per_pointer_and_takes_its_shader_index() {
    let (mut s, g) = resource();
    s.resize(0x2000, 0);
    put(&mut s, MODEL + 16, &2u16.to_le_bytes());
    sys_pointer(&mut s, MODEL + 8, 0x1000);
    sys_pointer(&mut s, 0x1000, GEOMETRY);
    sys_pointer(&mut s, 0x1008, GEOMETRY);
    sys_pointer(&mut s, MODEL + 32, 0x1100);
    put(&mut s, 0x1100, &[5, 0, 7, 0]);
    let meshes = &parse(&s, &g).unwrap()[0].meshes;
    assert_eq!((meshes.len(), meshes[0].shader, meshes[1].shader), (2, 5, 7));
    assert_eq!(meshes[0].positions, meshes[1].positions);
}

#[test]
fn a_model_without_shader_indices_uses_the_first_shader() {
    let (s, g) = resource();
    assert_eq!(parse(&s, &g).unwrap()[0].meshes[0].shader, 0);
}

#[test]
fn several_models_add_their_geometries_in_order() {
    let (mut s, g) = resource();
    s.resize(0x2000, 0);
    put(&mut s, LOD + 8, &2u16.to_le_bytes());
    sys_pointer(&mut s, MODELS + 8, 0x1000);
    let model = s[MODEL..MODEL + 0x100].to_vec();
    s[0x1000..0x1100].copy_from_slice(&model);
    sys_pointer(&mut s, 0x1000 + 32, 0x1200);
    put(&mut s, 0x1200, &[3, 0]);
    let meshes = &parse(&s, &g).unwrap()[0].meshes;
    assert_eq!(meshes.iter().map(|m| m.shader).collect::<Vec<_>>(), [0, 3]);
}

#[test]
fn a_drawable_name_that_is_not_terminated_within_the_system_part_is_an_error() {
    let (mut s, g) = resource();
    let end = s.len() - 3;
    put(&mut s, end, b"abc");
    sys_pointer(&mut s, 168, end);
    assert_eq!(parse(&s, &g).unwrap_err(), bad("a name without an end"));
}

#[test]
fn a_vertex_count_of_zero_or_without_the_flag_is_refused() {
    for word in [1u32, 4 << 10, 0, 1_000_001 << 10 | 1] {
        let err = error_after(|s, _| put(s, FORMAT + 0x138, &word.to_le_bytes()));
        assert_eq!(err, bad("an impossible vertex count"), "{word:#x}");
    }
}

#[test]
fn a_buffer_must_have_an_element_count_and_a_place() {
    let err = error_after(|s, _| put(s, VB + 8, &0u32.to_le_bytes()));
    assert_eq!(err, bad("a buffer of an impossible size"));
    let err = error_after(|s, _| put(s, VB + 24, &[0; 8]));
    assert_eq!(err, bad("a buffer that leads nowhere"));
}

#[test]
fn a_format_pointer_that_leads_nowhere_is_an_error() {
    let err = error_after(|s, _| put(s, VB + 64, &[0; 8]));
    assert_eq!(err, bad("a pointer that leads nowhere"));
}

#[test]
fn bounds_are_read_from_the_drawable() {
    let (s, g) = resource();
    let d = &parse(&s, &g).unwrap()[0];
    assert_eq!((d.bounds_min, d.bounds_max), ([0.0; 3], [1.0, 1.0, 0.0]));
    assert!(d.skeleton.is_none() && d.textures.is_none());
}
