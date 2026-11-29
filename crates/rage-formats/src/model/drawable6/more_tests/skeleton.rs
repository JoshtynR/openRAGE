use super::super::parse;
use super::support::*;
use crate::drawable::Skeleton;

const SKELETON: usize = 0x800;
const BONES: usize = 0x880;
const NAMES: usize = 0x9C0;

/// The square's resource with a skeleton of `count` bones in a chain; `edit` may damage it.
fn skeleton_after(count: u16, edit: impl Fn(&mut Vec<u8>)) -> Option<Skeleton> {
    let (mut s, g) = resource();
    s.resize(0xB00, 0);
    sys_pointer(&mut s, 24, SKELETON);
    sys_pointer(&mut s, SKELETON + 40, BONES);
    put(&mut s, SKELETON + 108, &count.to_le_bytes());
    for i in 0..usize::from(count.min(4)) {
        let at = BONES + i * 80;
        f32s(&mut s, at + 12, &[1.0]);
        f32s(&mut s, at + 16, &[i as f32, 0.0, 0.0]);
        f32s(&mut s, at + 32, &[1.0, 1.0, 1.0]);
        sys_pointer(&mut s, at + 48, NAMES + i * 8);
        put(&mut s, NAMES + i * 8, format!("b{i}\0").as_bytes());
        put(&mut s, at + 70, &(i as i16 - 1).to_le_bytes());
        put(&mut s, at + 74, &[i as u8 + 1]);
    }
    edit(&mut s);
    parse(&s, &g).unwrap().remove(0).skeleton
}

#[test]
fn a_chain_of_bones_is_read_with_parents_tags_and_transforms() {
    let skeleton = skeleton_after(3, |_| {}).unwrap();
    let found: Vec<_> = skeleton.bones.iter().map(|b| (b.name.as_str(), b.parent, b.tag)).collect();
    assert_eq!(found, [("b0", -1, 1), ("b1", 0, 2), ("b2", 1, 3)]);
    assert_eq!(skeleton.bones[2].translation, [2.0, 0.0, 0.0]);
    assert_eq!(skeleton.bones[2].rotation, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(skeleton.bones[2].scale, [1.0; 3]);
}

#[test]
fn a_skeleton_without_bones_or_with_too_many_is_dropped() {
    assert!(skeleton_after(0, |_| {}).is_none());
    assert!(skeleton_after(4097, |_| {}).is_none());
}

#[test]
fn a_rotation_that_is_not_a_unit_quaternion_drops_the_skeleton() {
    assert!(skeleton_after(2, |s| f32s(s, BONES + 80 + 12, &[2.0])).is_none());
    assert!(skeleton_after(2, |s| f32s(s, BONES + 80, &[0.5])).is_none());
    assert!(skeleton_after(2, |s| f32s(s, BONES + 80 + 12, &[f32::NAN])).is_none());
}

#[test]
fn a_parent_that_does_not_come_first_drops_the_skeleton() {
    assert!(skeleton_after(2, |s| put(s, BONES + 70, &[1, 0])).is_none());
    assert!(skeleton_after(2, |s| put(s, BONES + 80 + 70, &(-2i16).to_le_bytes())).is_none());
    assert!(skeleton_after(2, |s| put(s, BONES + 80 + 70, &[1, 0])).is_none());
}

#[test]
fn a_bone_without_a_readable_name_drops_the_skeleton() {
    assert!(skeleton_after(2, |s| put(s, BONES + 48, &[0; 8])).is_none());
}

#[test]
fn a_skeleton_whose_bone_list_leads_nowhere_is_dropped() {
    assert!(skeleton_after(2, |s| put(s, SKELETON + 40, &[0; 8])).is_none());
}

#[test]
fn a_model_for_the_skeletons_bone_count_takes_the_skeletons_bone_numbers() {
    let (mut s, mut g) = resource();
    s.resize(0xB00, 0);
    sys_pointer(&mut s, 24, SKELETON);
    sys_pointer(&mut s, SKELETON + 40, BONES);
    put(&mut s, SKELETON + 108, &[2, 0]);
    for i in 0..2usize {
        let at = BONES + i * 80;
        f32s(&mut s, at + 12, &[1.0]);
        sys_pointer(&mut s, at + 48, NAMES + i * 8);
        put(&mut s, NAMES + i * 8, format!("b{i}\0").as_bytes());
        put(&mut s, at + 70, &(i as i16 - 1).to_le_bytes());
    }
    put(&mut s, MODEL + 20, &[2, 0]);
    part(&mut s, 20, 0x00, 1, 62);
    g[..4].copy_from_slice(&[1, 1, 0, 1]);
    let mesh = &parse(&s, &g).unwrap()[0].meshes[0];
    assert_eq!(mesh.bone_indices[0], [1, 0, 0, 0]);
    assert!(mesh.bone_hashes.is_empty());
}

#[test]
fn bones_named_by_hash_are_mapped_onto_the_skeleton() {
    let (mut s, mut g) = resource();
    s.resize(0xB00, 0);
    sys_pointer(&mut s, 24, SKELETON);
    sys_pointer(&mut s, SKELETON + 40, BONES);
    put(&mut s, SKELETON + 108, &[2, 0]);
    for i in 0..2usize {
        let at = BONES + i * 80;
        f32s(&mut s, at + 12, &[1.0]);
        sys_pointer(&mut s, at + 48, NAMES + i * 8);
        put(&mut s, NAMES + i * 8, format!("b{i}\0").as_bytes());
        put(&mut s, at + 70, &(i as i16 - 1).to_le_bytes());
    }
    put(&mut s, MODEL + 20, &[2, 0]);
    sys_pointer(&mut s, MODEL + 40, 0xA00);
    put(&mut s, 0xA00, &rage_core::hash::joaat("b1").to_le_bytes());
    put(&mut s, 0xA04, &rage_core::hash::joaat("b0").to_le_bytes());
    part(&mut s, 20, 0x00, 1, 62);
    g[..4].copy_from_slice(&[0, 1, 0, 1]);
    let mesh = &parse(&s, &g).unwrap()[0].meshes[0];
    assert_eq!(mesh.bone_indices.iter().map(|b| b[0]).collect::<Vec<_>>(), [1, 0, 1, 0]);
    assert!(mesh.bone_hashes.is_empty());
}
