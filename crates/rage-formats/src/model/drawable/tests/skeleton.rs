use super::support::{Mem, SYS, drawable_at, enhanced_geometry, model, skeleton};
use super::*;

const BONES: [(&str, u16, i16, [f32; 3]); 3] =
    [("root", 100, -1, [0.0; 3]), ("arm", 200, 0, [10.0, 0.0, 0.0]), ("hand", 300, 1, [0.0, 5.0, 0.0])];

#[test]
fn a_gta5_skeleton_gives_its_bones() {
    let mut m = Mem::new();
    let sk = skeleton(&mut m, false, &BONES);
    let s = read_skeleton_gen(&m.res(159), sk, Gen::Enhanced).unwrap();
    assert_eq!(s.bones.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["root", "arm", "hand"]);
    assert_eq!(s.bones.iter().map(|b| (b.tag, b.parent)).collect::<Vec<_>>(), [(100, -1), (200, 0), (300, 1)]);
    assert_eq!(s.bones[1].translation, [10.0, 0.0, 0.0]);
    assert_eq!(s.bones[1].rotation, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(s.bones[1].scale, [1.0; 3]);
}

#[test]
fn an_rdr2_skeleton_keeps_its_fields_elsewhere() {
    let mut m = Mem::new();
    let sk = skeleton(&mut m, true, &BONES);
    let res = m.res(159);
    let s = read_skeleton_gen(&res, sk, Gen::Rdr2).unwrap();
    assert_eq!(
        s.bones.iter().map(|b| (b.name.as_str(), b.tag, b.parent)).collect::<Vec<_>>(),
        [("root", 100, -1), ("arm", 200, 0), ("hand", 300, 1)]
    );
    assert!(read_skeleton_gen(&res, sk, Gen::Enhanced).is_err(), "GTA V's layout finds no bones list there");
}

#[test]
fn a_skeleton_without_bones_or_with_too_many_is_invalid() {
    let mut m = Mem::new();
    let sk = skeleton(&mut m, false, &BONES);
    m.u16(sk + 0x5E, 2049);
    assert_eq!(read_skeleton_gen(&m.res(159), sk, Gen::Enhanced).unwrap_err().to_string(), "invalid skeleton");
    let mut m = Mem::new();
    let sk = skeleton(&mut m, false, &BONES);
    m.ptr(sk + 0x20, 0);
    assert_eq!(read_skeleton_gen(&m.res(159), sk, Gen::Enhanced).unwrap_err().to_string(), "invalid skeleton");
}

#[test]
fn a_bone_without_a_name_has_an_empty_one() {
    let mut m = Mem::new();
    let sk = skeleton(&mut m, false, &[("", 5, -1, [0.0; 3])]);
    let s = read_skeleton_gen(&m.res(159), sk, Gen::Enhanced).unwrap();
    assert_eq!(s.bones[0].name, "");
}

#[test]
fn world_transforms_apply_the_parents() {
    let mut m = Mem::new();
    let sk = skeleton(&mut m, false, &BONES);
    let s = read_skeleton_gen(&m.res(159), sk, Gen::Enhanced).unwrap();
    let world = s.world_transforms();
    assert_eq!(world.len(), 3);
    assert_eq!(math::transform_point(&world[2], [0.0; 3]), [10.0, 5.0, 0.0]);
    assert_eq!(math::transform_point(&world[1], [1.0, 0.0, 0.0]), [11.0, 0.0, 0.0]);
}

#[test]
fn a_parent_that_comes_later_is_ignored() {
    let s = Skeleton {
        bones: vec![
            Bone {
                parent: 1,
                translation: [1.0, 0.0, 0.0],
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0; 3],
                ..Default::default()
            },
            Bone {
                parent: -1,
                translation: [0.0, 2.0, 0.0],
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0; 3],
                ..Default::default()
            },
        ],
    };
    let world = s.world_transforms();
    assert_eq!(math::transform_point(&world[0], [0.0; 3]), [1.0, 0.0, 0.0]);
}

#[test]
fn bones_are_found_by_tag_name_and_hash() {
    let mut m = Mem::new();
    let sk = skeleton(&mut m, false, &BONES);
    let s = read_skeleton_gen(&m.res(159), sk, Gen::Enhanced).unwrap();
    assert_eq!(s.find_tag(300), Some(2));
    assert_eq!(s.find_tag(1), None);
    assert_eq!(s.find_name("ARM"), Some(1));
    assert_eq!(s.find_name("leg"), None);
    assert_eq!(s.find_hash(rage_core::hash::joaat("hand")), Some(2));
    assert_eq!(s.find_hash(1), None);
}

#[test]
fn a_drawable_with_a_skeleton_reads_it() {
    let mut m = Mem::new();
    let sk = skeleton(&mut m, false, &BONES);
    m.ptr(SYS + 0x18, sk);
    assert_eq!(parse_ydr(&m.res(159)).unwrap().skeleton.unwrap().bones.len(), 3);
}

#[test]
fn a_damaged_skeleton_is_left_out_of_the_drawable() {
    let mut m = Mem::new();
    let sk = skeleton(&mut m, false, &BONES);
    m.u16(sk + 0x5E, 3000);
    m.ptr(SYS + 0x18, sk);
    assert!(parse_ydr(&m.res(159)).unwrap().skeleton.is_none());
}

fn rigid_drawable(binding: u32) -> Drawable {
    let mut m = Mem::new();
    let sk = skeleton(&mut m, false, &BONES);
    m.ptr(SYS + 0x18, sk);
    let g = enhanced_geometry(&mut m, &[0, 1, 2]);
    let md = model(&mut m, &[g], None, 0x28, binding);
    drawable_at(&mut m, Some(SYS), 0, &[md]);
    parse_ydr(&m.res(159)).unwrap()
}

#[test]
fn a_model_attached_to_a_bone_moves_with_it() {
    let d = rigid_drawable(1 << 24);
    let mesh = &d.meshes[0];
    assert_eq!(mesh.positions[0], [10.0, 1.0, 2.0], "moved by the bone's place");
    assert_eq!(mesh.normals[0], [1.0, 0.0, 0.0]);
    assert_eq!(mesh.bone_indices, [[1, 0, 0, 0]; 3]);
    assert_eq!(mesh.bone_weights, [[1.0, 0.0, 0.0, 0.0]; 3]);
}

#[test]
fn a_model_on_a_bone_that_does_not_exist_stays_put() {
    let d = rigid_drawable(9 << 24);
    assert_eq!(d.meshes[0].positions[0], [0.0, 1.0, 2.0]);
    assert!(d.meshes[0].bone_indices.is_empty());
}

#[test]
fn a_skinned_model_is_not_attached_to_one_bone() {
    let d = rigid_drawable(1 << 24 | 1 << 8);
    assert_eq!(d.meshes[0].positions[0], [0.0, 1.0, 2.0]);
    assert!(d.meshes[0].bone_indices.is_empty());
}
