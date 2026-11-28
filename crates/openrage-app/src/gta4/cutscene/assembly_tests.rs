use rage_formats::clip::BoneTrack;

use super::*;

fn track(bone: u16, track: u8, format: u8) -> BoneTrack {
    BoneTrack { bone, format, track, ..Default::default() }
}

/// A two-frame animation of vector tracks that hold one value each.
fn animation(tracks: &[(u16, u8, [f32; 4])]) -> Animation {
    let list = tracks.iter().map(|(b, t, _)| track(*b, *t, 0)).collect();
    Animation::from_frames(2, 1.0, list, tracks.iter().map(|(.., v)| vec![*v; 2]).collect())
}

fn clip(name: &str, animation: usize) -> Clip {
    Clip { name: name.into(), parts: vec![ClipPart { animation, start: 0.0, end: 1.0, rate: 1.0 }], sequential: false }
}

fn assembly(clips: usize) -> Assembly {
    Assembly {
        out: ClipDictionary { clips: Vec::new(), animations: vec![Animation::empty()] },
        parts: vec![Vec::new(); clips],
        problems: Vec::new(),
    }
}

fn section_anims(dict: Option<ClipDictionary>) -> SectionAnims {
    SectionAnims { n: 2, dict, shift: [0.0; 3], length: 4.0 }
}

fn phil_dictionary() -> ClipDictionary {
    ClipDictionary {
        clips: vec![clip("CS_PhilB_0", 0), clip("cs_philb_head_0", 1), clip("camera_0", 2), clip("FillLight1_0", 3)],
        animations: vec![
            animation(&[(3, 0, [1.0, 0.0, 0.0, 0.0])]),
            animation(&[(9, 0, [2.0, 0.0, 0.0, 0.0])]),
            animation(&[(0, 7, [0.0, 0.0, 5.0, 0.0])]),
            animation(&[(0, 5, [0.0, 3.0, 0.0, 0.0])]),
        ],
    }
}

fn phil() -> CutModel {
    CutModel { index: 0, model: "CS_PhilB".into(), anim: "CS_PhilB_0".into(), face: Some("cs_philb_head_0".into()) }
}

#[test]
fn clips_are_found_by_name_ignoring_case() {
    let at = section_anims(Some(phil_dictionary()));
    assert_eq!(at.clip("cs_philb_0").map(|a| a.tracks[0].bone), Some(3));
    assert!(at.clip("nothing").is_none());
    assert!(section_anims(None).clip("cs_philb_0").is_none());
    let mut dict = phil_dictionary();
    dict.clips.push(Clip { name: "empty".into(), parts: Vec::new(), sequential: false });
    dict.clips.push(clip("dangling", 99));
    let at = section_anims(Some(dict));
    assert!(at.clip("empty").is_none());
    assert!(at.clip("dangling").is_none());
}

#[test]
fn a_part_plays_the_whole_section() {
    let part = section_anims(None).part(7);
    assert_eq!((part.animation, part.start, part.end, part.rate), (7, 0.0, 4.0, 1.0));
}

#[test]
fn an_actor_gets_its_body_and_face_animation() {
    let at = section_anims(Some(phil_dictionary()));
    let mut asm = assembly(2);
    let section = Section { models: vec![phil()], ..Section::default() };
    asm.add_actors(
        &at,
        &section,
        &[("cs_philb".to_owned(), "CS_PhilB".to_owned()), ("other".to_owned(), "X".to_owned())],
    );
    assert!(asm.problems.is_empty(), "{:?}", asm.problems);
    assert_eq!(asm.out.animations.len(), 2);
    let bones: Vec<u16> = asm.out.animations[1].tracks.iter().map(|t| t.bone).collect();
    assert_eq!(bones, [3, 9], "the body's tracks, then the face's");
    assert_eq!((asm.parts[0][0].animation, asm.parts[0][0].end), (1, 4.0));
    assert_eq!(asm.parts[1][0].animation, 0, "an actor that is not in the section plays nothing");
}

#[test]
fn missing_clips_are_problems_with_a_dictionary_and_silent_without() {
    let mut asm = assembly(1);
    let mut missing = phil();
    missing.anim = "gone_0".into();
    assert_eq!(asm.actor_clip(&section_anims(Some(phil_dictionary())), &missing), 0);
    assert_eq!(asm.problems, ["section 2: no clip gone_0"]);
    let mut no_face = phil();
    no_face.face = Some("gone_head".into());
    assert_eq!(asm.actor_clip(&section_anims(Some(phil_dictionary())), &no_face), 1);
    assert_eq!(asm.problems[1], "section 2: no facial clip gone_head");
    assert_eq!(asm.actor_clip(&section_anims(None), &phil()), 0);
    assert_eq!(asm.problems.len(), 2, "a section without its dictionary was reported once already");
}

#[test]
fn the_camera_defaults_to_camera_0() {
    let at = section_anims(Some(phil_dictionary()));
    let mut asm = assembly(3);
    asm.add_camera(&at, &Section::default(), 2);
    assert_eq!(asm.parts[2][0].animation, 1);
    asm.add_camera(&at, &Section { camera: Some("camera_9".into()), ..Section::default() }, 2);
    assert_eq!(asm.parts[2][1].animation, 0);
    assert_eq!(asm.problems, ["section 2: no camera clip camera_9"]);
}

#[test]
fn lights_are_matched_by_their_actor_key() {
    let at = section_anims(Some(phil_dictionary()));
    let mut asm = assembly(3);
    let section = Section { lights: vec!["FillLight1_0".into()], ..Section::default() };
    asm.add_lights(&at, &section, &["filllight1".to_owned(), "key".to_owned()], 1);
    assert_eq!((asm.parts[1][0].animation, asm.parts[2][0].animation), (1, 0));
    assert!(asm.problems.is_empty());
    let section = Section { lights: vec!["Key_0".into()], ..Section::default() };
    asm.add_lights(&at, &section, &["key".to_owned()], 2);
    assert_eq!(asm.problems, ["section 2: no light clip Key_0"]);
}

#[test]
fn the_root_motion_of_a_prop_becomes_its_mover() {
    let mut tracks = vec![track(0, 0, 0), track(0, 1, 1), track(0, 2, 0), track(4, 0, 0)];
    root_motion_to_mover(&mut tracks);
    let kinds: Vec<(u16, u8)> = tracks.iter().map(|t| (t.bone, t.track)).collect();
    assert_eq!(kinds, [(0, 5), (0, 6), (0, 2), (4, 0)]);
}

#[test]
fn an_animation_with_a_mover_keeps_its_tracks() {
    let body = animation(&[(0, 5, [1.0, 0.0, 0.0, 0.0]), (0, 0, [0.0, 2.0, 0.0, 0.0])]);
    let a = actor_animation(&body, None, [0.0; 3]);
    let kinds: Vec<(u16, u8)> = a.tracks.iter().map(|t| (t.bone, t.track)).collect();
    assert_eq!(kinds, [(0, 5), (0, 0)]);
}

#[test]
fn only_the_mover_and_the_camera_move_with_the_section() {
    let body = animation(&[
        (0, 5, [1.0, 1.0, 1.0, 0.0]),
        (0, 7, [2.0, 2.0, 2.0, 0.0]),
        (4, 5, [3.0, 3.0, 3.0, 0.0]),
        (0, 0, [4.0, 4.0, 4.0, 0.0]),
    ]);
    let a = actor_animation(&body, None, [10.0, 20.0, 30.0]);
    let at = |t: usize| a.value(t, 0.0).unwrap();
    assert_eq!(at(0), [11.0, 21.0, 31.0, 0.0]);
    assert_eq!(at(1), [12.0, 22.0, 32.0, 0.0]);
    assert_eq!(at(2), [3.0, 3.0, 3.0, 0.0], "not the root bone");
    assert_eq!(at(3), [4.0, 4.0, 4.0, 0.0], "not a mover track");
}

#[test]
fn face_tracks_the_body_has_are_not_added_twice() {
    let body = animation(&[(0, 5, [0.0; 4]), (7, 0, [1.0, 0.0, 0.0, 0.0])]);
    let face = Animation::from_frames(
        3,
        2.0,
        vec![track(7, 0, 0), track(9, 0, 0)],
        vec![vec![[5.0; 4]; 3], vec![[0.0; 4], [1.0, 0.0, 0.0, 0.0], [2.0, 0.0, 0.0, 0.0]]],
    );
    let a = actor_animation(&body, Some(&face), [0.0; 3]);
    let kinds: Vec<(u16, u8)> = a.tracks.iter().map(|t| (t.bone, t.track)).collect();
    assert_eq!(kinds, [(0, 5), (7, 0), (9, 0)]);
    assert_eq!(a.value(1, 0.0), Some([1.0, 0.0, 0.0, 0.0]), "the body's own value stays");
    assert_eq!(a.value(2, 0.0), Some([0.0; 4]));
    assert_eq!(a.value(2, 1.0), Some([1.0, 0.0, 0.0, 0.0]), "the body's last frame is at one second of the face's two");
}

#[test]
fn an_actor_clip_is_built_even_for_a_single_frame_body() {
    let body = Animation::from_frames(1, 0.0, vec![track(3, 0, 0)], vec![vec![[7.0, 0.0, 0.0, 0.0]]]);
    let face = Animation::from_frames(4, 1.0, vec![track(9, 0, 0)], vec![vec![[8.0, 0.0, 0.0, 0.0]; 4]]);
    let a = actor_animation(&body, Some(&face), [0.0; 3]);
    assert_eq!((a.frames, a.tracks.len()), (1, 2));
    assert_eq!(a.value(1, 0.0), Some([8.0, 0.0, 0.0, 0.0]));
}
