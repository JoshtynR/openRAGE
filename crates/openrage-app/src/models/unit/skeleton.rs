use super::support::{bone, drawable, skeleton, triangle};
use crate::models::fit_to_skeleton;

fn mesh_on(indices: Vec<[u16; 4]>) -> rage_formats::drawable::Mesh {
    let n = indices.len();
    let mut mesh = triangle(0);
    mesh.positions = vec![[0.0; 3]; n];
    mesh.bone_weights = vec![[1.0, 0.0, 0.0, 0.0]; n];
    mesh.bone_indices = indices;
    mesh
}

fn main_skeleton() -> rage_formats::drawable::Skeleton {
    skeleton(vec![
        bone("SKEL_ROOT", 100, -1, [0.0; 3]),
        bone("SKEL_Spine", 101, 0, [0.0; 3]),
        bone("SKEL_Head", 102, 1, [0.0; 3]),
    ])
}

#[test]
fn a_drawables_own_bone_order_is_mapped_to_the_models_by_tag() {
    let mut d = drawable(Vec::new(), vec![mesh_on(vec![[0, 1, 2, 0]])]);
    d.skeleton = Some(skeleton(vec![
        bone("SKEL_Head", 102, -1, [0.0; 3]),
        bone("SKEL_ROOT", 100, -1, [0.0; 3]),
        bone("SKEL_Spine", 101, -1, [0.0; 3]),
    ]));
    let mut parts = vec![("part".to_owned(), d)];
    fit_to_skeleton(&mut parts, &main_skeleton());
    assert_eq!(parts[0].1.meshes[0].bone_indices[0], [2, 0, 1, 2]);
}

#[test]
fn a_bone_the_model_lacks_follows_its_nearest_known_ancestor() {
    let mut d = drawable(Vec::new(), vec![mesh_on(vec![[0, 1, 2, 3]])]);
    d.skeleton = Some(skeleton(vec![
        bone("SKEL_Spine", 101, -1, [0.0; 3]),
        bone("FACIAL_A", 900, 0, [0.0; 3]),
        bone("FACIAL_B", 901, 1, [0.0; 3]),
        bone("LOOSE", 902, -1, [0.0; 3]),
    ]));
    let mut parts = vec![("part".to_owned(), d)];
    fit_to_skeleton(&mut parts, &main_skeleton());
    assert_eq!(parts[0].1.meshes[0].bone_indices[0], [1, 1, 1, 2]);
}

#[test]
fn a_drawable_without_a_skeleton_keeps_its_indices() {
    let mut parts = vec![("part".to_owned(), drawable(Vec::new(), vec![mesh_on(vec![[2, 1, 0, 0]])]))];
    fit_to_skeleton(&mut parts, &main_skeleton());
    assert_eq!(parts[0].1.meshes[0].bone_indices[0], [2, 1, 0, 0]);
}

#[test]
fn meshes_that_name_their_bones_by_tag_are_bound_by_tag_only() {
    let mut mesh = mesh_on(vec![[0, 1, 5, 0]]);
    mesh.bone_tags = vec![102, 100];
    let mut d = drawable(Vec::new(), vec![mesh]);
    d.skeleton = Some(skeleton(vec![bone("A", 7, -1, [0.0; 3])]));
    let mut parts = vec![("part".to_owned(), d)];
    fit_to_skeleton(&mut parts, &main_skeleton());
    let mesh = &parts[0].1.meshes[0];
    assert_eq!(mesh.bone_indices[0], [2, 0, 2, 2]);
    assert!(mesh.bone_tags.is_empty());
}

#[test]
fn a_tag_unknown_to_both_skeletons_falls_back_to_the_head_or_the_root() {
    let mut mesh = mesh_on(vec![[0, 0, 0, 0]]);
    mesh.bone_tags = vec![555];
    let mut parts = vec![("part".to_owned(), drawable(Vec::new(), vec![mesh.clone()]))];
    fit_to_skeleton(&mut parts, &main_skeleton());
    assert_eq!(parts[0].1.meshes[0].bone_indices[0], [2; 4]);
    let headless = skeleton(vec![bone("SKEL_ROOT", 100, -1, [0.0; 3])]);
    let mut parts = vec![("part".to_owned(), drawable(Vec::new(), vec![mesh]))];
    fit_to_skeleton(&mut parts, &headless);
    assert_eq!(parts[0].1.meshes[0].bone_indices[0], [0; 4]);
}
