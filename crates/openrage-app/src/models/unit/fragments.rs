use rage_formats::drawable::{Fragment, FragmentChild};
use rage_formats::math::{self, IDENTITY};

use super::support::{bone, close, drawable, skeleton, triangle};
use crate::models::{fragment_parts, is_rear_wheel, is_right_wheel, is_wheel_variant, wheel_source};

fn wheels(names: &[&str]) -> Vec<(String, usize)> {
    names.iter().enumerate().map(|(i, n)| (n.to_string(), i)).collect()
}

#[test]
fn wheel_sides_are_told_by_the_bone_name() {
    assert!(is_right_wheel("wheel_rf"));
    assert!(is_right_wheel("wheel_rr"));
    assert!(!is_right_wheel("wheel_lf"));
    assert!(!is_right_wheel("chassis"));
}

#[test]
fn wheel_axles_are_told_by_the_bone_name() {
    assert!(is_rear_wheel("wheel_lr"));
    assert!(is_rear_wheel("wheel_lm1"));
    assert!(is_rear_wheel("wheel_rm2"));
    assert!(!is_rear_wheel("wheel_lf"));
}

#[test]
fn rdr2_wheel_variants_are_the_fast_and_mod_bones() {
    assert!(is_wheel_variant("wheel_lf_fast"));
    assert!(is_wheel_variant("WHEEL_RF_MOD"));
    assert!(!is_wheel_variant("wheel_lf"));
    assert!(!is_wheel_variant("chassis_fast"));
}

#[test]
fn a_wheel_is_copied_from_the_same_side_and_axle_if_there_is_one() {
    let w = wheels(&["wheel_lf", "wheel_rf", "wheel_lr", "wheel_rr"]);
    assert_eq!(wheel_source(&w, "wheel_rr").unwrap().0, "wheel_rr");
    assert_eq!(wheel_source(&w, "wheel_lm1").unwrap().0, "wheel_lr");
}

#[test]
fn a_wheel_without_its_side_is_copied_from_its_axle_then_from_the_first() {
    let w = wheels(&["wheel_lf", "wheel_lr"]);
    assert_eq!(wheel_source(&w, "wheel_rr").unwrap().0, "wheel_lr");
    assert_eq!(wheel_source(&w, "wheel_rf").unwrap().0, "wheel_lf");
    let fronts = wheels(&["wheel_lf"]);
    assert_eq!(wheel_source(&fronts, "wheel_rr").unwrap().0, "wheel_lf");
    assert!(wheel_source(&[], "wheel_rr").is_none());
}

fn car() -> Fragment {
    let bones = vec![
        bone("chassis", 0, -1, [0.0; 3]),
        bone("wheel_lf", 1, 0, [-1.0, 1.0, 0.0]),
        bone("wheel_rf", 2, 0, [1.0, 1.0, 0.0]),
        bone("wheel_lr", 3, 0, [-1.0, -1.0, 0.0]),
        bone("wheel_rr", 4, 0, [1.0, -1.0, 0.0]),
        bone("wheel_lf_mesh", 5, 0, [0.0; 3]),
        bone("bonnet", 6, 0, [0.0, 2.0, 0.0]),
    ];
    let mut body = drawable(Vec::new(), vec![triangle(0)]);
    body.skeleton = Some(skeleton(bones));
    let child = |tag| FragmentChild { bone_tag: tag, drawable: drawable(Vec::new(), vec![triangle(0)]) };
    Fragment { drawable: body, children: vec![child(1), child(6)], cloths: Vec::new() }
}

#[test]
fn children_sit_on_their_bones_and_the_missing_wheels_are_copied() {
    let (drawables, parts) = fragment_parts(car(), "adder");
    assert_eq!(drawables.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["adder", "wheel_lf", "bonnet"]);
    let named = |n: &str| parts.iter().find(|p| p.name == n).unwrap();
    assert_eq!((named("adder").group.as_str(), named("adder").bone), ("Body", None));
    assert_eq!((named("bonnet").group.as_str(), named("bonnet").bone), ("Parts", Some(6)));
    assert_eq!(named("bonnet").transform[13], 2.0);
    assert_eq!(named("wheel_lf").bone, Some(1));
    for (name, x, y) in [("wheel_rf", 1.0, 1.0), ("wheel_lr", -1.0, -1.0), ("wheel_rr", 1.0, -1.0)] {
        let p = named(name);
        assert_eq!((p.group.as_str(), p.drawable, p.visible), ("Wheels", 1, true), "{name}");
        assert_eq!((p.transform[12], p.transform[13]), (x, y), "{name}");
    }
    assert!(parts.iter().all(|p| p.name != "wheel_lf_mesh"));
}

#[test]
fn a_wheel_on_the_other_side_is_turned_around() {
    let (_, parts) = fragment_parts(car(), "adder");
    let named = |n: &str| parts.iter().find(|p| p.name == n).unwrap();
    assert!(close(named("wheel_lr").transform[0], 1.0));
    let turned = named("wheel_rf").transform;
    assert!(close(turned[0], -1.0) && close(turned[5], -1.0) && close(turned[10], 1.0));
}

#[test]
fn a_child_on_an_unknown_bone_is_named_by_its_tag_and_left_in_place() {
    let body = drawable(Vec::new(), vec![triangle(0)]);
    let child = FragmentChild { bone_tag: 0xab, drawable: drawable(Vec::new(), vec![triangle(0)]) };
    let (drawables, parts) =
        fragment_parts(Fragment { drawable: body, children: vec![child], cloths: Vec::new() }, "x");
    assert_eq!(drawables[1].0, "part_00ab");
    assert_eq!((parts[1].group.as_str(), parts[1].bone, parts[1].transform), ("Parts", None, IDENTITY));
    assert_eq!(parts.len(), 2);
}

#[test]
fn several_cloths_are_numbered_after_the_first() {
    let cloth = || drawable(Vec::new(), vec![triangle(0)]);
    let fragment = Fragment { drawable: cloth(), children: Vec::new(), cloths: vec![cloth(), cloth(), cloth()] };
    let (drawables, parts) = fragment_parts(fragment, "flag");
    let names: Vec<&str> = parts.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["flag", "cloth", "cloth_1", "cloth_2"]);
    assert_eq!(drawables.len(), 4);
    assert!(parts[1..].iter().all(|p| p.group == "Cloth" && p.transform == math::IDENTITY));
    assert_eq!(parts[3].drawable, 3);
}
