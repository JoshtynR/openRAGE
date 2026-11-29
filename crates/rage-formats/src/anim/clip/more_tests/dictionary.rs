use super::super::*;
use super::support::*;

/// A GTA V clip dictionary: one animation (in the map twice), clips "walk" (one
/// animation), "idle" (two parts, one unknown), one of an unknown type and no name.
fn gta5() -> Img {
    let mut m = Img::new(0x1000);
    m.ptr(0x18, 0x100);
    m.ptr(0x28, 0x1C0);
    m.u16(0x30, 2);
    m.ptr(0x100 + 0x18, 0x140);
    m.u16(0x100 + 0x20, 2);
    m.ptr(0x140, 0x160);
    m.ptr(0x148, 0x190);
    m.ptr(0x160 + 8, 0x800);
    m.ptr(0x160 + 0x10, 0x1A0);
    m.ptr(0x1A0 + 8, 0x800);
    m.ptr(0x1C0, 0x1E0);
    m.ptr(0x1C8, 0x210);
    m.ptr(0x1E0 + 8, 0x400);
    m.ptr(0x210 + 8, 0x500);
    m.ptr(0x210 + 0x10, 0x230);
    m.ptr(0x230 + 8, 0x600);
    m.put(0x3C0, b"pack:/walk.clip\0");
    m.put(0x3E0, b"idle.clip\0");
    m.u32(0x400 + 0x10, 1);
    m.ptr(0x400 + 0x18, 0x3C0);
    m.ptr(0x400 + 0x50, 0x800);
    m.f32(0x400 + 0x58, 0.5);
    m.f32(0x400 + 0x5C, 2.0);
    m.f32(0x400 + 0x60, 1.5);
    m.u32(0x500 + 0x10, 2);
    m.ptr(0x500 + 0x18, 0x3E0);
    m.ptr(0x500 + 0x50, 0x580);
    m.u16(0x500 + 0x58, 2);
    m.f32(0x580 + 4, 1.0);
    m.f32(0x580 + 8, 1.0);
    m.ptr(0x580 + 0x10, 0x800);
    m.ptr(0x580 + 0x18 + 0x10, 0x900);
    m.u32(0x600 + 0x10, 3);
    m.u16(0x800 + 0x14, 3);
    m.u16(0x800 + 0x16, 3);
    m.f32(0x800 + 0x18, 2.0);
    m.ptr(0x800 + 0x40, 0xA00);
    m.u16(0x800 + 0x48, 1);
    m.ptr(0x800 + 0x50, 0xA40);
    m.u16(0x800 + 0x58, 2);
    m.ptr(0xA00, 0xB00);
    m.u32(0xA40, 5 | 1 << 16 | 1 << 24);
    m.u32(0xA44, 5);
    let channels = vec![ch(0, 0, 0, floats(&[0.0, 0.6, 0.0])), ch(1, 1, 0, floats(&[1.0, 2.0, 3.0]))];
    BlockSpec::new(9, channels).frames(3, 0, &[]).put(&mut m, 0xB00);
    m
}

#[test]
fn a_gta_v_dictionary_has_its_animation_once_and_its_clips_sorted() {
    let dict = parse_ycd(&gta5().res(1)).unwrap();
    assert_eq!(dict.animations.len(), 1);
    let names: Vec<&str> = dict.clips.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["", "idle", "walk"]);
    assert!(dict.clips.iter().all(|c| !c.sequential));
}

#[test]
fn the_animation_has_its_tracks_and_decoded_blocks() {
    let dict = parse_ycd(&gta5().res(1)).unwrap();
    let a = &dict.animations[0];
    assert_eq!((a.frames, a.frames_per_block, a.duration, a.flags), (3, 3, 2.0, 0));
    assert_eq!(a.block_frames(), [3]);
    assert_eq!((a.tracks[0].bone, a.tracks[0].format, a.tracks[0].track), (5, 1, 1));
    assert_eq!((a.tracks[1].bone, a.tracks[1].format, a.tracks[1].track), (5, 0, 0));
    approx(a.value(0, 1.0).unwrap(), [0.0, 0.6, 0.0, 0.8]);
    assert_eq!(a.value(1, 2.0), Some([1.0, 2.0, 3.0, 1.0]));
}

#[test]
fn a_clip_of_one_animation_has_its_range_and_rate() {
    let dict = parse_ycd(&gta5().res(1)).unwrap();
    let walk = &dict.clips[2];
    assert_eq!(walk.parts.len(), 1);
    let p = &walk.parts[0];
    assert_eq!((p.animation, p.start, p.end, p.rate), (0, 0.5, 2.0, 1.5));
    assert_eq!(walk.duration(), 1.0);
}

#[test]
fn a_clip_list_leaves_out_parts_with_unknown_animations() {
    let dict = parse_ycd(&gta5().res(1)).unwrap();
    let idle = &dict.clips[1];
    assert_eq!(idle.parts.len(), 1);
    assert_eq!((idle.parts[0].start, idle.parts[0].end, idle.parts[0].rate), (0.0, 1.0, 1.0));
}

#[test]
fn a_clip_of_an_unknown_type_has_no_parts() {
    let dict = parse_ycd(&gta5().res(1)).unwrap();
    assert!(dict.clips[0].parts.is_empty());
}

#[test]
fn a_dictionary_without_an_animation_map_has_clips_without_parts() {
    let mut m = gta5();
    m.put(0x18, &[0; 8]);
    let dict = parse_ycd(&m.res(1)).unwrap();
    assert!(dict.animations.is_empty());
    assert!(dict.clips.iter().all(|c| c.parts.is_empty()));
    assert_eq!(dict.clips.len(), 3);
}

#[test]
fn a_clip_name_that_cannot_be_read_is_empty() {
    let mut m = gta5();
    m.ptr(0x400 + 0x18, 0x9000);
    let dict = parse_ycd(&m.res(1)).unwrap();
    assert!(dict.clips.iter().all(|c| c.name != "walk"));
    assert_eq!(dict.clips.iter().filter(|c| c.name.is_empty()).count(), 2);
}

#[test]
fn implausible_animations_are_refused() {
    for at in [0x800 + 0x48, 0x800 + 0x58] {
        let mut m = gta5();
        m.u16(at, 5000);
        assert_eq!(parse_ycd(&m.res(1)).unwrap_err().to_string(), "implausible animation");
    }
}

#[test]
fn a_damaged_block_fails_the_dictionary() {
    let mut m = gta5();
    m.ptr(0xA00, 0xFF0);
    assert!(parse_ycd(&m.res(1)).is_err());
    assert!(parse_ycd(&Resource { version: 1, system: vec![0; 0x20], graphics: vec![] }).is_err());
}

#[test]
fn a_chain_that_loops_back_is_cut_off() {
    let mut m = Img::new(0x100);
    m.ptr(0x00, 0x20);
    m.ptr(0x20 + 8, 0x80);
    m.ptr(0x20 + 0x10, 0x20);
    let res = m.res(1);
    assert_eq!(map_objects(&res, BASE, 1).unwrap().len(), 100_000);
    assert!(map_objects(&res, BASE, 0).unwrap().is_empty());
}

#[test]
fn null_entries_are_not_objects() {
    let mut m = Img::new(0x100);
    m.ptr(0x00, 0x20);
    m.ptr(0x08, 0x40);
    m.ptr(0x40 + 8, 0x80);
    let res = m.res(1);
    assert_eq!(map_objects(&res, BASE, 2).unwrap(), [BASE + 0x80]);
}

const SINGLE: u32 = 1;

/// An RDR2 dictionary: two animation dictionaries (one animation shared, and a null one),
/// a clip with three parts (one without layers) and a single-animation clip of an unknown animation.
fn rdr2() -> Img {
    let mut m = Img::new(0x800);
    m.ptr(0x48, 0x100);
    m.u16(0x50, 2);
    m.ptr(0x70, 0x110);
    m.u16(0x78, 3);
    m.ptr(0x100, 0x1A0);
    m.ptr(0x108, 0x1D0);
    m.ptr(0x1A0 + 8, 0x200);
    m.ptr(0x1D0 + 8, 0x540);
    m.ptr(0x110, 0x600);
    m.ptr(0x110 + 0x20, 0x630);
    m.ptr(0x600 + 0x48, 0x660);
    m.u16(0x600 + 0x50, 1);
    m.ptr(0x630 + 0x48, 0x6D0);
    m.u16(0x630 + 0x50, 2);
    m.ptr(0x660, 0x6A0);
    m.ptr(0x6A0 + 8, 0x400);
    m.ptr(0x6D0, 0x6A0);
    m.ptr(0x6D8, 0x6F0);
    m.ptr(0x6A0 + 0x10, 0);
    m.ptr(0x6F0 + 8, 0x480);
    for (anim, flags) in [(0x400, 7u16), (0x480, 9)] {
        m.u16(anim + 0x20, flags);
        m.u16(anim + 0x24, 31);
        m.u16(anim + 0x26, 16);
        m.f32(anim + 0x28, 1.5);
    }
    m.put(0x3C0, b"pack:/two_parts.clip\0");
    m.ptr(0x200 + 0x28, 0x3C0);
    m.u32(0x200 + 0x20, 2);
    m.ptr(0x200 + 0x68, 0x280);
    m.u16(0x200 + 0x70, 3);
    m.ptr(0x280, 0x2E0);
    m.u16(0x288, 1);
    m.u16(0x280 + 0x18 + 8, 0);
    m.ptr(0x280 + 0x30, 0x320);
    m.u16(0x280 + 0x30 + 8, 1);
    for (layer, anim, end) in [(0x2E0, 0x400, 2.0f32), (0x320, 0x480, 3.0)] {
        m.ptr(layer, anim);
        m.f32(layer + 0x2C, end);
        m.f32(layer + 0x30, 2.0);
    }
    m.u32(0x540 + 0x20, SINGLE);
    m.ptr(0x540 + 0x68, 0x500);
    m
}

#[test]
fn an_rdr2_dictionary_reads_each_shared_animation_once_with_its_flags() {
    let dict = parse_ycd(&rdr2().res(RDR2_VERSION)).unwrap();
    assert_eq!(dict.animations.len(), 2);
    assert_eq!((dict.animations[0].flags, dict.animations[0].frames, dict.animations[0].frames_per_block), (7, 31, 16));
    assert_eq!((dict.animations[1].flags, dict.animations[1].duration), (9, 1.5));
}

#[test]
fn rdr2_clips_with_several_parts_play_them_in_a_row() {
    let dict = parse_ycd_rdr2(&rdr2().res(RDR2_VERSION)).unwrap();
    let two = dict.clips.iter().find(|c| c.name == "two_parts").unwrap();
    assert!(two.sequential);
    let parts: Vec<(usize, f32, f32)> = two.parts.iter().map(|p| (p.animation, p.end, p.rate)).collect();
    assert_eq!(parts, [(0, 2.0, 2.0), (1, 3.0, 2.0)]);
    assert_eq!(two.duration(), 2.5);
}

#[test]
fn an_rdr2_clip_of_an_unknown_animation_has_no_parts() {
    let dict = parse_ycd_rdr2(&rdr2().res(RDR2_VERSION)).unwrap();
    let unnamed = dict.clips.iter().find(|c| c.name.is_empty()).unwrap();
    assert!(unnamed.parts.is_empty() && !unnamed.sequential);
}

#[test]
fn an_implausible_rdr2_animation_is_refused() {
    for at in [0x400 + 0x58, 0x400 + 0x68] {
        let mut m = rdr2();
        m.u16(at, 4097);
        assert_eq!(parse_ycd_rdr2(&m.res(RDR2_VERSION)).unwrap_err().to_string(), "implausible animation");
    }
}

#[test]
fn a_gta_v_reading_of_an_rdr2_dictionary_finds_nothing() {
    let res = rdr2().res(1);
    let dict = parse_ycd(&res).unwrap();
    assert!(dict.animations.is_empty() && dict.clips.is_empty());
    assert_eq!(parse_ycd(&Resource { version: RDR2_VERSION, ..res }).unwrap().animations.len(), 2);
}
