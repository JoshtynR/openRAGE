use super::super::*;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_body_is_bodyshell_then_chassis_then_the_first_bone() {
    assert_eq!(Bones::new(names(&["a", "chassis", "BodyShell"])).body_name(), "BodyShell");
    assert_eq!(Bones::new(names(&["a", "Chassis", "b"])).body_name(), "Chassis");
    assert_eq!(Bones::new(names(&["first", "b"])).body_name(), "first");
    assert_eq!(Bones::new(Vec::new()).body_name(), "");
}

#[test]
fn only_skeletons_with_a_chassis_or_bodyshell_are_vehicles() {
    assert!(Bones::is_vehicle(&names(&["x", "CHASSIS"])));
    assert!(Bones::is_vehicle(&names(&["bodyshell"])));
    assert!(!Bones::is_vehicle(&names(&["pelvis", "head"])));
    assert!(!Bones::is_vehicle(&[]));
}

#[test]
fn a_part_goes_on_the_bone_of_its_name_and_is_listed_once() {
    let mut bones = Bones::new(names(&["chassis", "bonnet", "door_dside_f"]));
    assert_eq!(bones.bone_of("door_dside_f.001"), 2);
    assert_eq!(bones.bone_of("door_dside_f.001"), 2);
    assert_eq!(bones.bone_of("bonnet_3"), 1);
    assert_eq!(
        bones.matched,
        [("door_dside_f.001".into(), "door_dside_f".into()), ("bonnet_3".into(), "bonnet".into())]
    );
    assert!(bones.unmatched.is_empty());
}

#[test]
fn a_part_without_a_bone_goes_on_the_body_and_is_listed_once() {
    let mut bones = Bones::new(names(&["chassis", "bodyshell", "bonnet"]));
    assert_eq!(bones.bone_of("mystery"), 1);
    assert_eq!(bones.bone_of("mystery"), 1);
    assert_eq!(bones.unmatched, ["mystery"]);
}

#[test]
fn the_unnamed_part_is_never_listed() {
    let mut bones = Bones::new(names(&["chassis", "bonnet"]));
    assert_eq!(bones.bone_of(""), 0);
    assert!(bones.unmatched.is_empty() && bones.matched.is_empty());
}

#[test]
fn parts_named_after_bones_with_models_of_their_own_are_left_out() {
    let mut bones = Bones::new(names(&["chassis", "wheel_lf", "bonnet"])).with_own_models(vec!["WHEEL_LF".into()]);
    assert!(bones.leaves_out("wheel_lf_2"));
    assert!(bones.leaves_out("wheel_lf_2"));
    assert!(!bones.leaves_out("bonnet"));
    assert!(!bones.leaves_out("unknown"));
    assert_eq!(bones.left_out, ["wheel_lf_2"]);
}

#[test]
fn without_models_of_their_own_nothing_is_left_out() {
    let mut bones = Bones::new(names(&["chassis", "wheel_lf"]));
    assert!(!bones.leaves_out("wheel_lf"));
    assert!(bones.left_out.is_empty());
}
