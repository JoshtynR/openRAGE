use super::super::*;
use super::support::*;

#[test]
fn a_skeleton_is_read_with_parents_names_and_transforms() {
    let (mut m, g) = base();
    put(&mut m, 0x0C, S + 0x400);
    put(&mut m, 0x400, S + 0x480);
    put16(&mut m, 0x414, 3);
    for i in 0..3usize {
        let b = 0x480 + i * 0xE0;
        put(&mut m, b, S + 0x780 + i as u32 * 8);
        text(&mut m, 0x780 + i * 8, &format!("bone{i}"));
        put16(&mut m, b + 0x16, 100 + i as u16);
        putf(&mut m, b + 0x20, i as f32);
        putf(&mut m, b + 0x4C, 1.0);
    }
    put(&mut m, 0x480 + 0xE0 + 0x10, S + 0x480);
    put(&mut m, 0x480 + 2 * 0xE0 + 0x10, S + 0x480 + 0xE0);
    let sk = parse_wdr(&resource(m, g)).unwrap().skeleton.unwrap();
    let rows: Vec<_> = sk.bones.iter().map(|b| (b.name.as_str(), b.parent, b.tag)).collect();
    assert_eq!(rows, [("bone0", -1, 100), ("bone1", 0, 101), ("bone2", 1, 102)]);
    assert_eq!(sk.bones[2].translation, [2.0, 0.0, 0.0]);
    assert_eq!(sk.bones[2].rotation, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(sk.bones[2].scale, [1.0; 3]);
}

#[test]
fn a_parent_that_is_not_an_earlier_bone_is_no_parent() {
    let bones = 0x5000_0480u64;
    assert_eq!(parent_index(bones + 0xE0, bones, 2), 1);
    assert_eq!(parent_index(bones + 0xE0, bones, 1), -1);
    assert_eq!(parent_index(bones + 0xE1, bones, 3), -1);
    assert_eq!(parent_index(bones - 0xE0, bones, 3), -1);
    assert_eq!(parent_index(0, bones, 3), -1);
}

#[test]
fn a_skeleton_that_makes_no_sense_is_left_out() {
    let skeleton = |count: u16, bones: u32| {
        let (mut m, g) = base();
        put(&mut m, 0x0C, S + 0x400);
        put(&mut m, 0x400, bones);
        put16(&mut m, 0x414, count);
        parse_wdr(&resource(m, g)).unwrap().skeleton
    };
    assert!(skeleton(2049, S + 0x480).is_none());
    assert!(skeleton(2, 0).is_none());
    assert!(skeleton(2, S + 0x1F00).is_none(), "bones running past the memory");
    assert_eq!(skeleton(0, S + 0x480).unwrap().bones.len(), 0);
}

#[test]
fn a_bone_without_a_name_pointer_has_an_empty_name() {
    let (mut m, g) = base();
    put(&mut m, 0x0C, S + 0x400);
    put(&mut m, 0x400, S + 0x480);
    put16(&mut m, 0x414, 1);
    let sk = parse_wdr(&resource(m, g)).unwrap().skeleton.unwrap();
    assert_eq!(sk.bones[0].name, "");
}
