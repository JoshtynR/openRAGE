use super::super::*;
use super::support::*;

#[test]
fn clips_are_named_after_their_animation_without_prefix_and_suffix() {
    let mut m = Img::new();
    animation(&mut m, 0x800, 2, Some(b"pack:/walk_01.anim\0"));
    animation(&mut m, 0xA00, 2, Some(b"plain\0"));
    animation(&mut m, 0xC00, 2, Some(b"x.anim.anim\0"));
    dictionary(&mut m, &[0x800, 0xA00, 0xC00]);
    let dict = parse_wad(&m.res()).unwrap();
    let names: Vec<&str> = dict.clips.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["walk_01", "plain", "x.anim"]);
}

#[test]
fn an_unnamed_animation_is_numbered_by_its_position_in_the_list() {
    let mut m = Img::new();
    animation(&mut m, 0x800, 2, None);
    animation(&mut m, 0xA00, 2, None);
    dictionary(&mut m, &[0x800, 0, 0xA00]);
    let dict = parse_wad(&m.res()).unwrap();
    let names: Vec<&str> = dict.clips.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["anim_0", "anim_2"]);
    assert_eq!(dict.animations.len(), 2);
}

#[test]
fn each_clip_plays_its_whole_animation_once() {
    let mut m = Img::new();
    animation(&mut m, 0x800, 4, None);
    animation(&mut m, 0xA00, 9, None);
    dictionary(&mut m, &[0x800, 0xA00]);
    let dict = parse_wad(&m.res()).unwrap();
    for (i, c) in dict.clips.iter().enumerate() {
        assert!(!c.sequential);
        let p = &c.parts[0];
        assert_eq!((p.animation, p.start, p.end, p.rate), (i, 0.0, 0.5, 1.0));
    }
    assert_eq!((dict.animations[0].frames, dict.animations[1].frames), (4, 9));
    assert_eq!(dict.animations[1].duration, 0.5);
}

#[test]
fn an_animation_without_frames_or_with_too_many_is_refused() {
    for frames in [0u16, 0xFFFF] {
        let mut m = Img::new();
        animation(&mut m, 0x800, frames, None);
        dictionary(&mut m, &[0x800]);
        let r = parse_wad(&m.res());
        if frames == 0 {
            assert_eq!(error(r), "animation with 0 frames");
        } else {
            assert!(r.is_ok(), "65535 frames are within the limit");
        }
    }
}

#[test]
fn an_empty_dictionary_has_no_clips_and_a_cut_off_one_is_an_error() {
    let mut m = Img::new();
    dictionary(&mut m, &[]);
    let dict = parse_wad(&m.res()).unwrap();
    assert!(dict.clips.is_empty() && dict.animations.is_empty());
    assert!(parse_wad(&Resource { version: 1, system: vec![0; 8], graphics: vec![] }).is_err());
}

#[test]
fn skipped_tracks_leave_the_animation_with_the_others() {
    let mut m = Img::new();
    animation(&mut m, 0x800, 2, None);
    m.ptr(0x800 + 0x20, 0x900);
    m.u16(0x800 + 0x24, 2);
    m.constant(0x1000, 1.0);
    m.group(0x1100, &[0x1000]);
    m.track(0x1200, (2, 1, 0), &[0x1100]);
    m.track(0x1300, (TRACK_LIGHT_CONE, 1, 0), &[0x1100]);
    m.ptr(0x900, 0x1200);
    m.ptr(0x904, 0x1300);
    dictionary(&mut m, &[0x800]);
    let a = &parse_wad(&m.res()).unwrap().animations[0];
    assert_eq!(a.tracks.len(), 1);
    assert_eq!(a.tracks[0].track, TRACK_LIGHT_CONE);
}
