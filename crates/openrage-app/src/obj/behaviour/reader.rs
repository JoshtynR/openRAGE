use super::super::*;

const QUAD: &str = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\n";

fn err(text: &str) -> String {
    read(text).unwrap_err().to_string()
}

#[test]
fn a_quad_is_fanned_into_two_triangles() {
    let meshes = read(&format!("{QUAD}f 1 2 3 4\n")).unwrap();
    assert_eq!(meshes[0].indices, [0, 1, 2, 0, 2, 3]);
    assert_eq!(meshes[0].positions.len(), 4);
}

#[test]
fn a_pentagon_gives_three_triangles_around_its_first_corner() {
    let text = "v 0 0 0\nv 1 0 0\nv 2 0 0\nv 2 1 0\nv 0 1 0\nf 1 2 3 4 5\n";
    assert_eq!(read(text).unwrap()[0].indices, [0, 1, 2, 0, 2, 3, 0, 3, 4]);
}

#[test]
fn negative_indices_count_from_the_end() {
    let meshes = read(&format!("{QUAD}f -4 -3 -2\n")).unwrap();
    assert_eq!(meshes[0].positions, [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0]]);
}

#[test]
fn axes_and_texture_coordinates_are_converted() {
    let text = "v 1 2 3\nv 0 0 0\nv 0 0 1\nvt 0.25 0.75\nvn 0 1 0\nf 1/1/1 2/1/1 3/1/1\n";
    let mesh = &read(text).unwrap()[0];
    assert_eq!(mesh.positions[0], [1.0, -3.0, 2.0]);
    assert_eq!(mesh.normals[0], [0.0, -0.0, 1.0]);
    assert_eq!(mesh.uvs[0], [0.25, 0.25]);
}

#[test]
fn the_other_corner_forms_are_understood() {
    let text = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvn 0 1 0\nf 1//1 2//1 3//1\nf 1/1 2/1 3/1\nf 1 2 3\n";
    let mesh = &read(text).unwrap()[0];
    assert_eq!(mesh.positions.len(), 9, "different attribute combinations are different vertices");
    assert!(mesh.normals.is_empty(), "not every corner had a normal");
}

#[test]
fn normals_are_kept_only_when_every_corner_has_one() {
    let all = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvn 0 0 1\nf 1//1 2//1 3//1\n";
    assert_eq!(read(all).unwrap()[0].normals, [[0.0, -1.0, 0.0]; 3]);
    let some = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvn 0 0 1\nf 1//1 2//1 3\n";
    assert!(read(some).unwrap()[0].normals.is_empty());
}

#[test]
fn texture_coordinates_are_dropped_when_no_face_uses_one() {
    let text = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0.5 0.5\nf 1 2 3\n";
    assert!(read(text).unwrap()[0].uvs.is_empty());
}

#[test]
fn a_texture_coordinate_without_v_has_v_zero() {
    let text = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0.5\nf 1/1 2/1 3/1\n";
    assert_eq!(read(text).unwrap()[0].uvs[0], [0.5, 1.0]);
}

#[test]
fn a_corner_used_twice_is_one_vertex() {
    let mesh = &read(&format!("{QUAD}f 1 2 3\nf 1 3 4\n")).unwrap()[0];
    assert_eq!(mesh.positions.len(), 4);
    assert_eq!(mesh.indices, [0, 1, 2, 0, 2, 3]);
}

#[test]
fn there_is_one_mesh_per_material_in_order_of_appearance() {
    let text = format!("{QUAD}usemtl b\nf 1 2 3\nusemtl a\nf 1 3 4\nusemtl b\nf 2 3 4\n");
    let meshes = read(&text).unwrap();
    let names: Vec<_> = meshes.iter().map(|m| m.material.as_str()).collect();
    assert_eq!(names, ["b", "a"]);
    assert_eq!(meshes[0].indices.len(), 6);
}

#[test]
fn faces_before_any_material_use_default_and_names_may_have_spaces() {
    let text = format!("{QUAD}f 1 2 3\nusemtl Body Paint\nf 1 3 4\n");
    let meshes = read(&text).unwrap();
    assert_eq!(meshes[0].material, "default");
    assert_eq!(meshes[1].material, "Body Paint");
}

#[test]
fn a_material_without_faces_makes_no_mesh() {
    let meshes = read(&format!("{QUAD}usemtl unused\nusemtl used\nf 1 2 3\n")).unwrap();
    assert_eq!(meshes.len(), 1);
    assert_eq!(meshes[0].material, "used");
}

#[test]
fn parts_are_named_by_objects_and_groups_and_a_name_is_one_part() {
    let text = format!("{QUAD}o Door Left\nf 1 2 3\ng body\nf 1 3 4\no Door Left\nf 2 3 4\n");
    let mesh = &read(&text).unwrap()[0];
    assert_eq!(mesh.part_names, ["Door Left", "body"]);
    assert_eq!(mesh.parts, [0, 0, 0, 1, 1, 1, 0], "the last face reuses two vertices of the first one");
}

#[test]
fn faces_before_a_part_belong_to_the_unnamed_one() {
    let mesh = &read(&format!("{QUAD}f 1 2 3\no named\nf 1 3 4\n")).unwrap()[0];
    assert_eq!(mesh.part_names, ["", "named"]);
}

#[test]
fn comments_blank_lines_and_other_directives_are_ignored() {
    let text = format!("# a comment\n\nmtllib x.mtl\ns off\nl 1 2\n{QUAD}f 1 2 3\n");
    assert_eq!(read(&text).unwrap()[0].indices, [0, 1, 2]);
}

#[test]
fn windows_line_endings_and_extra_spaces_are_fine() {
    let text = "v 0 0 0\r\nv  1   0 0\r\nv 0 1 0\r\n\r\nf 1 2 3  \r\n";
    assert_eq!(read(text).unwrap()[0].positions[1], [1.0, -0.0, 0.0]);
}

#[test]
fn a_file_without_faces_is_an_error() {
    assert_eq!(err(QUAD), "the OBJ file has no faces");
    assert_eq!(err(""), "the OBJ file has no faces");
}

#[test]
fn a_vertex_with_a_missing_or_bad_number_names_the_line() {
    assert_eq!(err("v 0 0 0\nv 1 2\n"), "line 2: number missing or invalid");
    assert_eq!(err("v 0 0 0\nv 1 two 3\n"), "line 2: number missing or invalid");
    assert_eq!(err("vt\n"), "line 1: number missing or invalid");
    assert_eq!(err("vt 0.5 x\n"), "line 1: number missing or invalid");
    assert_eq!(err("\n\nvn 1 2\n"), "line 3: number missing or invalid");
}

#[test]
fn a_face_with_a_bad_index_names_the_line_and_the_index() {
    assert_eq!(err(&format!("{QUAD}f 1 2 x\n")), "line 5: bad index \"x\"");
    assert_eq!(err(&format!("{QUAD}f 1 2 1.5\n")), "line 5: bad index \"1.5\"");
    assert_eq!(err(&format!("{QUAD}f 1 2 /\n")), "line 5: bad index \"\"");
}

#[test]
fn an_index_past_the_end_or_zero_is_out_of_range() {
    assert_eq!(err(&format!("{QUAD}f 1 2 5\n")), "line 5: index 5 out of range");
    assert_eq!(err(&format!("{QUAD}f 1 2 0\n")), "line 5: index 0 out of range");
    assert_eq!(err(&format!("{QUAD}f 1 2 -5\n")), "line 5: index -5 out of range");
    assert_eq!(err(&format!("{QUAD}f 1/1 2 3\n")), "line 5: index 1 out of range", "no texture coordinates");
    assert_eq!(err(&format!("{QUAD}f 1//1 2 3\n")), "line 5: index 1 out of range", "no normals");
}

#[test]
fn a_face_needs_three_corners() {
    assert_eq!(err(&format!("{QUAD}f 1 2\n")), "line 5: a face needs at least three corners");
    assert_eq!(err(&format!("{QUAD}f\n")), "line 5: a face needs at least three corners");
}

#[test]
fn single_helpers_report_what_they_read() {
    assert_eq!(index("3", 5, 1).unwrap(), 2);
    assert_eq!(index("-1", 5, 1).unwrap(), 4);
    assert!(index("6", 5, 1).is_err());
    let mut used = false;
    assert_eq!(optional_index(None, 3, 1, &mut used).unwrap(), 0);
    assert_eq!(optional_index(Some(""), 3, 1, &mut used).unwrap(), 0);
    assert!(!used);
    assert_eq!(optional_index(Some("2"), 3, 1, &mut used).unwrap(), 2, "the index plus one");
    assert!(used);
    assert_eq!(num(Some("1e2"), 1).unwrap(), 100.0);
    assert!(num(None, 7).unwrap_err().to_string().starts_with("line 7"));
}
