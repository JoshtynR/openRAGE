use super::super::*;
use super::support::*;
use rage_formats::clip::BoneTrack;
use rage_formats::expression::{BlendAxis, BlendSource};

/// Bones 10 (root) and 11 (its child); tracks from index 1: translation, rotation and scale of
/// bone 10 (1–3), translation and rotation of bone 11 (4–5), a facial control of bone 7 (6).
fn rig() -> (Rig, Vec<Track>) {
    let mut rig = Rig::new(&[10, 11]);
    rig.parents[1] = Some(0);
    let tracks =
        vec![track(10, 0, 0), track(10, 1, 1), track(10, 2, 0), track(11, 0, 0), track(11, 1, 1), track(7, 24, 2)];
    (rig, tracks)
}

fn read(rig: &mut Rig, tracks: &[Track], ops: Vec<Op>) -> [f32; 4] {
    rig.eval(tracks.to_vec(), ops).0.expect("a value was written")
}

fn with_translation(rig: &mut Rig, bone: usize, rest: [f32; 3], pose: [f32; 3]) {
    rig.rest[bone].translation = rest;
    rig.pose[bone].translation = pose;
}

#[test]
fn tracks_of_known_bones_are_bone_slots_and_the_rest_are_controls() {
    let (rig, tracks) = rig();
    let program = rig.program(tracks, 0, Vec::new());
    assert!(matches!(program.slots[0], Slot::Bone(0, 0)));
    assert!(matches!(program.slots[1], Slot::Bone(0, 1)));
    assert!(matches!(program.slots[3], Slot::Bone(1, 0)));
    assert!(matches!(program.slots[5], Slot::Control((7, 24), None, 2)));
}

#[test]
fn a_control_is_bound_to_the_animation_track_of_the_same_bone_and_type() {
    let (mut rig, tracks) = rig();
    let animation_track = BoneTrack { bone: 7, format: 2, track: 24, bone_hash: 0, kind_hash: 0 };
    rig.animation = Animation::from_frames(1, 0.0, vec![animation_track], vec![vec![[0.75; 4]]]);
    let program = rig.program(tracks, 0, Vec::new());
    assert!(matches!(program.slots[5], Slot::Control((7, 24), Some(0), 2)));
}

#[test]
fn a_bone_track_whose_bone_is_not_in_the_skeleton_is_a_control() {
    let rig = Rig::new(&[10]);
    let program = rig.program(vec![track(55, 0, 0), track(10, 3, 0)], 0, Vec::new());
    assert!(matches!(program.slots[0], Slot::Control((55, 0), None, 0)));
    assert!(matches!(program.slots[1], Slot::Control((10, 3), None, 0)), "a track type past scale is no bone slot");
}

#[test]
fn getting_reads_translation_rotation_and_scale() {
    let (mut rig, tracks) = rig();
    rig.pose[0].translation = [1.0, 2.0, 3.0];
    rig.pose[0].rotation = quarter_z();
    rig.pose[0].scale = [4.0, 5.0, 6.0];
    assert_close4(read(&mut rig, &tracks, vec![op(0x06, 1, 0)]), [1.0, 2.0, 3.0, 0.0]);
    assert_close4(read(&mut rig, &tracks, vec![op(0x06, 2, 0)]), quarter_z());
    assert_close4(read(&mut rig, &tracks, vec![op(0x06, 3, 0)]), [4.0, 5.0, 6.0, 0.0]);
}

#[test]
fn getting_an_offset_subtracts_the_rest_pose() {
    let (mut rig, tracks) = rig();
    with_translation(&mut rig, 0, [0.5, 0.0, 0.0], [1.0, 2.0, 3.0]);
    rig.rest[0].rotation = quarter_z();
    rig.pose[0].rotation = ID;
    rig.rest[0].scale = [1.0, 2.0, 3.0];
    rig.pose[0].scale = [2.0, 2.0, 2.0];
    assert_close4(read(&mut rig, &tracks, vec![op(0x08, 1, 0)]), [0.5, 2.0, 3.0, 0.0]);
    assert_close4(read(&mut rig, &tracks, vec![op(0x08, 2, 0)]), conjugate(quarter_z()));
    assert_close4(read(&mut rig, &tracks, vec![op(0x08, 3, 0)]), [1.0, 0.0, -1.0, 0.0]);
}

#[test]
fn getting_a_component_splats_it_and_rotations_give_euler_angles() {
    let (mut rig, tracks) = rig();
    rig.pose[0].translation = [1.0, 2.0, 3.0];
    rig.pose[0].rotation = from_euler([0.3, 0.0, 0.0]);
    assert_close4(read(&mut rig, &tracks, vec![op(0x07, 1, 1)]), [2.0; 4]);
    assert_close4(read(&mut rig, &tracks, vec![op(0x07, 2, 0)]), [0.3; 4]);
    assert_close4(read(&mut rig, &tracks, vec![op(0x07, 1, 5)]), [2.0; 4]);
    rig.rest[0].translation = [1.0, 0.0, 0.0];
    assert_close4(read(&mut rig, &tracks, vec![op(0x09, 1, 0)]), [0.0; 4]);
    assert_close4(read(&mut rig, &tracks, vec![op(0x09, 1, 2)]), [3.0; 4]);
}

#[test]
fn a_track_that_does_not_exist_reads_zeros() {
    let (mut rig, tracks) = rig();
    assert_close4(read(&mut rig, &tracks, vec![op(0x06, 40, 0)]), [0.0; 4]);
    assert_close4(read(&mut rig, &tracks, vec![op(0x07, 40, 2)]), [0.0; 4]);
}

#[test]
fn a_control_reads_the_frame_value_then_a_rest_value_by_format() {
    let (mut rig, tracks) = rig();
    assert_close4(read(&mut rig, &tracks, vec![op(0x06, 6, 0)]), [0.0; 4]);
    let quaternion_control = [track(8, 24, 1)];
    assert_close4(read(&mut rig, &quaternion_control, vec![op(0x06, 1, 0)]), ID);
    let animation_track = BoneTrack { bone: 7, format: 2, track: 24, bone_hash: 0, kind_hash: 0 };
    rig.animation = Animation::from_frames(1, 0.0, vec![animation_track], vec![vec![[0.75; 4]]]);
    assert_close4(read(&mut rig, &tracks, vec![op(0x06, 6, 0)]), [0.75; 4]);
    rig.controls.insert((7, 24), [0.25; 4]);
    assert_close4(read(&mut rig, &tracks, vec![op(0x06, 6, 0)]), [0.25; 4]);
}

#[test]
fn a_track_is_valid_when_a_bone_has_it_or_a_value_exists() {
    let (mut rig, tracks) = rig();
    let valid = |rig: &mut Rig, track| read(rig, &tracks, vec![op(0x20, track, 0)]);
    assert_eq!(valid(&mut rig, 1), [1.0; 4]);
    assert_eq!(valid(&mut rig, 6), [0.0; 4]);
    assert_eq!(valid(&mut rig, 40), [0.0; 4]);
    rig.controls.insert((7, 24), [0.0; 4]);
    assert_eq!(valid(&mut rig, 6), [1.0; 4]);
    let animation_track = BoneTrack { bone: 7, format: 2, track: 24, bone_hash: 0, kind_hash: 0 };
    let mut other = Rig::new(&[10]);
    other.animation = Animation::from_frames(1, 0.0, vec![animation_track], vec![vec![[0.5; 4]]]);
    assert_eq!(read(&mut other, &tracks[5..], vec![op(0x20, 1, 0)]), [1.0; 4]);
}

#[test]
fn the_model_transform_applies_the_parents() {
    let (mut rig, tracks) = rig();
    rig.pose[0].translation = [1.0, 0.0, 0.0];
    rig.pose[0].rotation = quarter_z();
    rig.pose[1].translation = [1.0, 0.0, 0.0];
    assert_close4(read(&mut rig, &tracks, vec![op(0x0A, 4, 0)]), [1.0, 1.0, 0.0, 0.0]);
    assert_close4(read(&mut rig, &tracks, vec![op(0x0A, 5, 0)]), quarter_z());
    assert_close4(read(&mut rig, &tracks, vec![op(0x0A, 6, 0)]), ID);
    assert_close4(read(&mut rig, &tracks, vec![op(0x0A, 40, 0)]), ID);
}

#[test]
fn a_rotation_in_model_space_is_taken_into_the_parents_space() {
    let (mut rig, tracks) = rig();
    rig.pose[0].rotation = quarter_z();
    let into_child = vec![Op::Push(quarter_z()), op(0x23, 5, 0)];
    assert_close4(read(&mut rig, &tracks, into_child), ID);
    let into_root = vec![Op::Push(quarter_z()), op(0x23, 2, 0)];
    assert_close4(read(&mut rig, &tracks, into_root), quarter_z());
    let into_control = vec![Op::Push([0.0, 0.0, 2.0, 0.0]), op(0x23, 6, 0)];
    assert_close4(read(&mut rig, &tracks, into_control), [0.0, 0.0, 1.0, 0.0]);
}

#[test]
fn setting_writes_the_pose_absolutely_or_from_the_rest() {
    let (mut rig, tracks) = rig();
    rig.rest[0].translation = [1.0, 1.0, 1.0];
    rig.rest[0].scale = [2.0; 3];
    rig.eval(tracks.clone(), vec![Op::Push([5.0, 6.0, 7.0, 9.0]), op(0x26, 1, 0)]);
    assert_eq!(rig.pose[0].translation, [5.0, 6.0, 7.0]);
    rig.eval(tracks.clone(), vec![Op::Push([5.0, 6.0, 7.0, 9.0]), op(0x28, 1, 0)]);
    assert_eq!(rig.pose[0].translation, [6.0, 7.0, 8.0]);
    rig.eval(tracks.clone(), vec![Op::Push([3.0, 3.0, 3.0, 0.0]), op(0x26, 3, 0)]);
    assert_eq!(rig.pose[0].scale, [3.0; 3]);
    rig.eval(tracks, vec![Op::Push([1.0, 0.0, -1.0, 0.0]), op(0x28, 3, 0)]);
    assert_eq!(rig.pose[0].scale, [3.0, 2.0, 1.0]);
}

#[test]
fn setting_a_rotation_normalises_it_and_an_offset_rotation_follows_the_rest() {
    let (mut rig, tracks) = rig();
    rig.eval(tracks.clone(), vec![Op::Push([0.0, 0.0, 2.0, 0.0]), op(0x26, 2, 0)]);
    assert_close4(rig.pose[0].rotation, [0.0, 0.0, 1.0, 0.0]);
    rig.rest[0].rotation = quarter_z();
    rig.eval(tracks.clone(), vec![Op::Push(quarter_z()), op(0x28, 2, 0)]);
    assert_close4(rig.pose[0].rotation, [0.0, 0.0, 1.0, 0.0]);
    rig.eval(tracks, vec![Op::Push([0.0; 4]), op(0x26, 2, 0)]);
    assert_close4(rig.pose[0].rotation, ID);
}

#[test]
fn setting_one_component_keeps_the_others() {
    let (mut rig, tracks) = rig();
    rig.pose[0].translation = [1.0, 2.0, 3.0];
    rig.eval(tracks.clone(), vec![Op::Push([9.0, 0.0, 0.0, 0.0]), op(0x27, 1, 1)]);
    assert_eq!(rig.pose[0].translation, [1.0, 9.0, 3.0]);
    rig.rest[0].translation = [1.0, 0.0, 0.0];
    rig.eval(tracks.clone(), vec![Op::Push([5.0; 4]), op(0x29, 1, 1)]);
    assert_eq!(rig.pose[0].translation, [1.0, 5.0, 3.0]);
    rig.pose[0].rotation = from_euler([0.1, 0.2, 0.3]);
    rig.eval(tracks, vec![Op::Push([0.5; 4]), op(0x27, 2, 0)]);
    let e = to_euler(rig.pose[0].rotation);
    assert_close4(e, [0.5, 0.2, 0.3, 0.0]);
}

#[test]
fn setting_a_control_stores_it_for_the_other_expressions() {
    let (mut rig, tracks) = rig();
    rig.eval(tracks, vec![Op::Push([0.4; 4]), op(0x26, 6, 0)]);
    assert_eq!(rig.controls.get(&(7, 24)), Some(&[0.4; 4]));
}

#[test]
fn values_that_are_not_finite_or_have_no_track_are_never_written() {
    let (mut rig, tracks) = rig();
    rig.pose[0].translation = [1.0, 1.0, 1.0];
    rig.eval(tracks.clone(), vec![Op::Push([f32::NAN, 0.0, 0.0, 0.0]), op(0x26, 1, 0)]);
    rig.eval(tracks.clone(), vec![Op::Push([f32::INFINITY, 0.0, 0.0, 0.0]), op(0x26, 1, 0)]);
    rig.eval(tracks.clone(), vec![Op::Push([8.0; 4]), op(0x26, 40, 0)]);
    assert_eq!(rig.pose[0].translation, [1.0, 1.0, 1.0]);
    assert_eq!(rig.pose[1].translation, [0.0; 3]);
    assert!(!rig.controls.contains_key(&(7, 24)));
}

#[test]
fn popping_a_track_value_drops_it_and_unknown_kinds_do_nothing() {
    let (mut rig, tracks) = rig();
    let (value, left) = rig.eval(tracks.clone(), vec![Op::Push([1.0; 4]), Op::Push([2.0; 4]), op(0x2A, 0, 0)]);
    assert_eq!((value, left), (Some([1.0; 4]), 0));
    let (value, left) = rig.eval(tracks, vec![Op::Push([3.0; 4]), op(0x00, 1, 0), op(0x2B, 1, 0)]);
    assert_eq!((value, left), (Some([3.0; 4]), 0));
}

fn source(track: u16, component: u8, axes: [BlendAxis; 3]) -> BlendSource {
    BlendSource { track, component, axes }
}

fn line(weight: f32, offset: f32) -> BlendAxis {
    BlendAxis { weights: vec![weight], offsets: vec![offset], thresholds: Vec::new() }
}

#[test]
fn a_blend_sums_the_lines_of_its_sources_per_axis() {
    let (mut rig, tracks) = rig();
    rig.pose[0].translation = [0.0, 0.5, 0.0];
    let sources = vec![
        source(1, 1, [line(2.0, 1.0), line(0.0, 3.0), BlendAxis::default()]),
        source(1, 1, [line(1.0, 0.0), line(1.0, 0.0), line(4.0, 0.0)]),
    ];
    let out = read(&mut rig, &tracks, vec![Op::Blend { quaternion: false, sources }]);
    assert_close4(out, [2.5, 3.5, 2.0, 0.0]);
}

#[test]
fn a_blend_picks_the_segment_by_the_threshold_and_reads_nothing_from_a_missing_track() {
    let (mut rig, tracks) = rig();
    let piecewise = BlendAxis { weights: vec![1.0, 2.0], offsets: vec![0.0, -1.0], thresholds: vec![0.0] };
    let sources = vec![source(1, 0, [piecewise.clone(), BlendAxis::default(), BlendAxis::default()])];
    rig.pose[0].translation = [-0.5, 0.0, 0.0];
    let below = read(&mut rig, &tracks, vec![Op::Blend { quaternion: false, sources: sources.clone() }]);
    assert_close4(below, [-0.5, 0.0, 0.0, 0.0]);
    rig.pose[0].translation = [0.5, 0.0, 0.0];
    let above = read(&mut rig, &tracks, vec![Op::Blend { quaternion: false, sources }]);
    assert_close4(above, [0.0, 0.0, 0.0, 0.0]);
    let missing = vec![source(40, 0, [line(5.0, 0.25), BlendAxis::default(), BlendAxis::default()])];
    assert_close4(
        read(&mut rig, &tracks, vec![Op::Blend { quaternion: false, sources: missing }]),
        [0.25, 0.0, 0.0, 0.0],
    );
}

#[test]
fn a_rotation_blend_turns_its_sums_into_a_quaternion() {
    let (mut rig, tracks) = rig();
    let sources = vec![source(40, 0, [line(0.0, 0.0), line(0.0, 0.0), line(0.0, std::f32::consts::FRAC_PI_2)])];
    assert_close4(read(&mut rig, &tracks, vec![Op::Blend { quaternion: true, sources }]), quarter_z());
}
