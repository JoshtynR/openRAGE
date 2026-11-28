use rage_core::hash::joaat;
use rage_formats::drawable::Mesh;

use super::*;

const HALF: f32 = std::f32::consts::FRAC_1_SQRT_2;

fn bone(name: &str, parent: i16, translation: [f32; 3], rotation: [f32; 4]) -> Bone {
    Bone { name: name.into(), tag: 0, parent, translation, rotation, scale: [1.0; 3] }
}

fn plain(name: &str, parent: i16, translation: [f32; 3]) -> Bone {
    bone(name, parent, translation, [0.0, 0.0, 0.0, 1.0])
}

fn close(a: &[f32], b: &[f32]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
}

#[test]
fn drawables_are_named_after_themselves_or_their_number() {
    let called = |n: &str| Drawable { name: n.into(), ..Default::default() };
    let list = named(vec![called("body"), called(""), called("hair")]);
    let names: Vec<&str> = list.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["body", "drawable 1", "hair"]);
    assert!(named(Vec::new()).is_empty());
}

#[test]
fn quaternions_multiply_like_rotations() {
    let identity = [0.0, 0.0, 0.0, 1.0];
    let (i, j) = ([1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]);
    assert_eq!(turned(identity, i), i);
    assert_eq!(turned(i, identity), i);
    assert_eq!(turned(i, j), [0.0, 0.0, 1.0, 0.0]);
    assert_eq!(turned(j, i), [0.0, 0.0, -1.0, 0.0]);
    assert_eq!(turned(i, i), [0.0, 0.0, 0.0, -1.0]);
}

#[test]
fn a_loose_bone_keeps_its_place_below_its_new_parent() {
    let skeleton = Skeleton {
        bones: vec![
            bone("SKEL_ROOT", -1, [0.0, 0.0, 1.0], [0.0, 0.0, HALF, HALF]),
            plain("SKEL_Head", 0, [0.0, 0.0, 0.5]),
        ],
    };
    let mut loose = plain("GM_Hair", -1, [1.0, 0.0, 1.0]);
    attach(&mut loose, &skeleton, 0);
    assert!(close(&loose.translation, &[0.0, -1.0, 0.0]), "{:?}", loose.translation);
    assert!(close(&loose.rotation, &[0.0, 0.0, -HALF, HALF]), "{:?}", loose.rotation);
}

#[test]
fn attaching_below_a_bone_with_a_parent_undoes_the_whole_chain() {
    let skeleton = Skeleton {
        bones: vec![bone("SKEL_ROOT", -1, [0.0; 3], [0.0, 0.0, HALF, HALF]), plain("SKEL_Head", 0, [0.0, 0.0, 2.0])],
    };
    let mut loose = plain("GM_Hair", -1, [0.0, 0.0, 3.0]);
    attach(&mut loose, &skeleton, 1);
    assert!(close(&loose.translation, &[0.0, 0.0, 1.0]), "{:?}", loose.translation);
    assert!(close(&loose.rotation, &[0.0, 0.0, -HALF, HALF]), "{:?}", loose.rotation);
}

fn base(names: &[(&str, &[&str])]) -> Vec<(String, Skeleton)> {
    names
        .iter()
        .map(|(file, bones)| {
            let bones = bones.iter().map(|b| plain(b, -1, [0.0; 3])).collect();
            (file.to_string(), Skeleton { bones })
        })
        .collect()
}

fn wanted(names: &[&str]) -> HashSet<u32> {
    names.iter().map(|n| joaat(n)).collect()
}

#[test]
fn the_skeleton_with_more_of_the_bones_wins() {
    let bases = base(&[("a.#ft", &["SKEL_Head"]), ("b.#ft", &["SKEL_Head", "SKEL_Neck"])]);
    let best = best_base(&bases, "x.#dd", &wanted(&["SKEL_Head", "SKEL_Neck"])).unwrap();
    assert!(std::ptr::eq(best, &bases[1].1));
}

#[test]
fn of_equal_skeletons_the_one_named_like_the_file_wins() {
    let bases = base(&[("crm_cat.#ft", &["SKEL_Head"]), ("crm_dog.#ft", &["SKEL_Head"])]);
    let best = best_base(&bases, "dog_coat.#dd", &wanted(&["SKEL_Head"])).unwrap();
    assert!(std::ptr::eq(best, &bases[1].1));
    let first = best_base(&bases, "other.#dd", &wanted(&["SKEL_Head"])).unwrap();
    assert!(std::ptr::eq(first, &bases[0].1));
}

#[test]
fn the_sex_in_the_file_name_beats_a_name_alike_when_the_bones_tie() {
    let bases = base(&[("ambient_femalebody.#ft", &["SKEL_Head"]), ("ambient_malebody.#ft", &["SKEL_Head"])]);
    let male = best_base(&bases, "shirt_ma1_00.#dd", &wanted(&["SKEL_Head"])).unwrap();
    assert!(std::ptr::eq(male, &bases[1].1));
    let female = best_base(&bases, "shirt_fb2_00.#dd", &wanted(&["SKEL_Head"])).unwrap();
    assert!(std::ptr::eq(female, &bases[0].1));
}

#[test]
fn without_bases_or_matches_there_is_no_skeleton() {
    assert!(best_base(&[], "x.#dd", &wanted(&["SKEL_Head"])).is_none());
    let bases = base(&[("dog.#ft", &["SKEL_Tail"])]);
    assert!(best_base(&bases, "x.#dd", &wanted(&["SKEL_Head"])).is_none());
    assert!(best_base(&bases, "x.#dd", &HashSet::new()).is_none());
}

#[test]
fn drawables_that_bind_to_their_own_bones_need_no_other_skeleton() {
    let mesh = Mesh { bone_indices: vec![[0, 1, 0, 0]], ..Default::default() };
    let mut drawables = vec![("part".to_owned(), Drawable { meshes: vec![mesh], ..Default::default() })];
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("no-such-game");
    assert!(bind(&game, "shirt_mr1_000.#dd", &mut drawables).is_none());
    assert_eq!(drawables[0].1.meshes[0].bone_indices, [[0, 1, 0, 0]]);
}

#[test]
fn a_game_without_base_skeletons_leaves_the_meshes_unbound() {
    let mesh = Mesh { bone_hashes: vec![joaat("SKEL_Head")], bone_indices: vec![[0, 0, 0, 0]], ..Default::default() };
    let mut drawables = vec![("part".to_owned(), Drawable { meshes: vec![mesh], ..Default::default() })];
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("no-such-game");
    assert!(bind(&game, "shirt_mr1_000.#dd", &mut drawables).is_none());
    assert_eq!(drawables[0].1.meshes[0].bone_hashes, [joaat("SKEL_Head")]);
}

fn body() -> Skeleton {
    Skeleton {
        bones: vec![
            plain("SKEL_ROOT", -1, [0.0; 3]),
            plain("SKEL_Spine", 0, [0.0, 0.0, 1.0]),
            plain("SKEL_Head", 1, [0.0, 0.0, 0.5]),
        ],
    }
}

#[test]
fn a_drawables_own_bones_are_added_below_their_parents_and_its_meshes_follow() {
    let own = Skeleton { bones: vec![plain("SKEL_ROOT", -1, [0.0; 3]), plain("GM_Cape", 0, [0.0, 0.0, 1.2])] };
    let mesh = Mesh { bone_indices: vec![[1, 0, 9, 0]], ..Default::default() };
    let mut drawables =
        vec![("cape".to_owned(), Drawable { meshes: vec![mesh], skeleton: Some(own), ..Default::default() })];
    let mut skeleton = body();
    bind_to(&mut skeleton, &mut drawables);
    assert_eq!(skeleton.bones.len(), 4);
    assert_eq!((skeleton.bones[3].name.as_str(), skeleton.bones[3].parent), ("GM_Cape", 0));
    assert_eq!(drawables[0].1.meshes[0].bone_indices, [[3, 0, 9, 0]]);
}

#[test]
fn a_bone_with_a_known_name_is_not_added_twice() {
    let own = Skeleton { bones: vec![plain("SKEL_Head", -1, [0.0; 3])] };
    let mesh = Mesh { bone_indices: vec![[0, 0, 0, 0]], ..Default::default() };
    let mut drawables =
        vec![("hat".to_owned(), Drawable { meshes: vec![mesh], skeleton: Some(own), ..Default::default() })];
    let mut skeleton = body();
    bind_to(&mut skeleton, &mut drawables);
    assert_eq!(skeleton.bones.len(), 3);
    assert_eq!(drawables[0].1.meshes[0].bone_indices, [[2, 2, 2, 2]]);
}

#[test]
fn weights_on_known_bones_are_made_to_sum_to_one() {
    let mesh = Mesh {
        positions: vec![[0.0; 3]],
        bone_indices: vec![[0, 1, 2, 0]],
        bone_weights: vec![[0.4, 0.4, 0.2, 0.0]],
        bone_hashes: vec![joaat("SKEL_Head"), joaat("SKEL_Spine"), joaat("nobody")],
        ..Default::default()
    };
    let mut drawables = vec![("p".to_owned(), Drawable { meshes: vec![mesh], ..Default::default() })];
    let mut skeleton = body();
    bind_to(&mut skeleton, &mut drawables);
    let mesh = &drawables[0].1.meshes[0];
    assert_eq!(mesh.bone_indices[0][..2], [2, 1]);
    assert!(mesh.bone_hashes.is_empty());
    assert!(close(&mesh.bone_weights[0], &[0.5, 0.5, 0.0, 0.0]));
}

#[test]
fn a_vertex_with_little_weight_on_known_bones_follows_the_nearest_body_bone() {
    let mesh = Mesh {
        positions: vec![[0.0, 0.0, 1.45]],
        bone_indices: vec![[0, 1, 0, 0]],
        bone_weights: vec![[0.2, 0.7, 0.0, 0.0]],
        bone_hashes: vec![joaat("SKEL_Head"), joaat("nobody")],
        ..Default::default()
    };
    let mut drawables = vec![("p".to_owned(), Drawable { meshes: vec![mesh], ..Default::default() })];
    let mut skeleton = body();
    bind_to(&mut skeleton, &mut drawables);
    let mesh = &drawables[0].1.meshes[0];
    assert_eq!((mesh.bone_indices[0], mesh.bone_weights[0]), ([2, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]));
}
