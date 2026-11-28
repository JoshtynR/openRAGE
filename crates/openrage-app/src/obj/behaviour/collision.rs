use super::super::*;

fn mesh(material: &str, vertices: usize, triangles: &[u32]) -> ObjMesh {
    ObjMesh {
        material: material.into(),
        positions: (0..vertices).map(|i| [i as f32, 0.0, 0.0]).collect(),
        indices: triangles.to_vec(),
        ..Default::default()
    }
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_materials_triangles_take_the_game_material_of_that_name() {
    let meshes = [mesh("Concrete", 3, &[0, 1, 2]), mesh(" metal_solid ", 4, &[0, 1, 2, 1, 2, 3])];
    let (out, matched) = collision_mesh(&meshes, &names(&["default", "CONCRETE", "METAL_SOLID"]));
    assert_eq!(out.materials, [Some(1), Some(2), Some(2)]);
    assert_eq!(
        matched,
        [("Concrete".to_string(), Some("CONCRETE".to_string())), (" metal_solid ".into(), Some("METAL_SOLID".into()))]
    );
}

#[test]
fn the_vertices_of_all_meshes_are_joined_and_the_indices_follow() {
    let meshes = [mesh("a", 3, &[0, 1, 2]), mesh("b", 3, &[2, 1, 0])];
    let (out, _) = collision_mesh(&meshes, &[]);
    assert_eq!(out.positions.len(), 6);
    assert_eq!(out.positions[3], [0.0, 0.0, 0.0]);
    assert_eq!(out.indices, [0, 1, 2, 5, 4, 3]);
}

#[test]
fn a_material_the_game_does_not_know_has_no_material_index() {
    let (out, matched) = collision_mesh(&[mesh("grass", 3, &[0, 1, 2])], &names(&["concrete"]));
    assert_eq!(out.materials, [None]);
    assert_eq!(matched, [("grass".to_string(), None)]);
}

#[test]
fn a_material_is_reported_once_however_many_meshes_use_it() {
    let meshes = [mesh("a", 3, &[0, 1, 2]), mesh("a", 3, &[0, 1, 2])];
    let (out, matched) = collision_mesh(&meshes, &names(&["a"]));
    assert_eq!(matched.len(), 1);
    assert_eq!(out.materials, [Some(0), Some(0)]);
}

#[test]
fn a_material_number_past_what_a_byte_holds_has_no_index() {
    let many: Vec<String> = (0..300).map(|i| format!("m{i}")).collect();
    let (out, matched) = collision_mesh(&[mesh("m299", 3, &[0, 1, 2]), mesh("m255", 3, &[0, 1, 2])], &many);
    assert_eq!(out.materials, [None, Some(255)]);
    assert_eq!(matched[0].1.as_deref(), Some("m299"));
}

#[test]
fn nothing_gives_an_empty_collision() {
    let (out, matched) = collision_mesh(&[], &[]);
    assert!(out.positions.is_empty() && out.indices.is_empty() && out.materials.is_empty() && matched.is_empty());
}
