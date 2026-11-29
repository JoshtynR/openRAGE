use super::*;
use rage_core::hash::joaat;

const BASE: u64 = 0x5000_0000;

struct Img(Vec<u8>);

impl Img {
    fn put(&mut self, at: usize, bytes: &[u8]) {
        self.0[at..at + bytes.len()].copy_from_slice(bytes);
    }
    fn u16(&mut self, at: usize, v: u16) {
        self.put(at, &v.to_le_bytes());
    }
    fn u32(&mut self, at: usize, v: u32) {
        self.put(at, &v.to_le_bytes());
    }
    fn f32(&mut self, at: usize, v: f32) {
        self.put(at, &v.to_le_bytes());
    }
    fn ptr(&mut self, at: usize, to: usize) {
        self.put(at, &(BASE + to as u64).to_le_bytes());
    }
    fn res(self) -> Resource {
        Resource { version: 0, system: self.0, graphics: Vec::new() }
    }
}

struct AnimSpec {
    bone: &'static str,
    frames: u16,
    duration: f32,
}

/// A layer: the animation it plays and its start, end and rate.
type Layer = (usize, [f32; 3]);

/// A clip: the layers of each part, with each part's duration.
struct ClipSpec {
    name: &'static str,
    kind: u32,
    parts: Vec<(f32, Vec<Layer>)>,
}

fn clip(name: &'static str, parts: Vec<(f32, Vec<Layer>)>) -> ClipSpec {
    ClipSpec { name, kind: 2, parts }
}

const LAYER: [f32; 3] = [0.0, 1.0, 1.0];

fn animation_at(k: usize) -> usize {
    0x1000 + k * 0x200
}

/// A static rotation of the bone, `frames` frames long, in a single block.
fn put_animation(m: &mut Img, k: usize, a: &AnimSpec) {
    let at = animation_at(k);
    let (list, block, tracks) = (at + 0x80, at + 0x90, at + 0x140);
    m.u16(at + 0x24, a.frames);
    m.u16(at + 0x26, a.frames);
    m.f32(at + 0x28, a.duration);
    m.ptr(at + 0x50, list);
    m.u16(at + 0x58, 1);
    m.ptr(at + 0x60, tracks);
    m.u16(at + 0x68, 1);
    m.ptr(list, block);
    m.u32(tracks, joaat(a.bone));
    m.u32(tracks + 4, BONE_ROTATION);
    m.u32(tracks + 8, 0);
    m.u32(block + 4, 12 + 22 + 8);
    m.u32(block + 12, 12);
    m.u16(block + 0x16, a.frames);
    m.0[block + 0x1E] = 11;
    for (i, v) in [0.0f32, 0.6, 0.0].iter().enumerate() {
        m.f32(block + 0x20 + i * 4, *v);
    }
    m.0[block + 0x20 + 12] = 1;
}

fn dictionary(anims: &[AnimSpec], clips: &[ClipSpec]) -> Img {
    let mut m = Img(vec![0; 0x2000]);
    m.ptr(0x38, 0x100);
    m.put(0x100, b"test\0");
    m.ptr(0x70, 0x130);
    m.u16(0x78, 1);
    m.ptr(0x130, 0x200);
    m.ptr(0x200 + 0x48, 0x260);
    m.u16(0x200 + 0x50, anims.len() as u16);
    for (k, a) in anims.iter().enumerate() {
        put_animation(&mut m, k, a);
        m.ptr(0x260 + k * 8, 0x280 + k * 0x20);
        m.ptr(0x280 + k * 0x20 + 8, animation_at(k));
    }
    m.ptr(0x48, 0x320);
    m.u16(0x50, clips.len() as u16);
    for (i, c) in clips.iter().enumerate() {
        m.ptr(0x320 + i * 8, 0x340 + i * 0x20);
        m.ptr(0x340 + i * 0x20 + 8, 0x400 + i * 0x80);
        let at = 0x400 + i * 0x80;
        m.u32(at + 0x20, c.kind);
        m.put(at + 0x28, c.name.as_bytes());
        m.ptr(at + 0x68, 0x600 + i * 0x60);
        m.u16(at + 0x70, c.parts.len() as u16);
        for (p, (duration, layers)) in c.parts.iter().enumerate() {
            let part = 0x600 + i * 0x60 + p * 0x18;
            let first = 0x800 + (i * 4 + p * 2) * 0x38;
            m.ptr(part, first);
            m.u16(part + 8, layers.len() as u16);
            m.f32(part + 0x10, *duration);
            for (l, (anim, range)) in layers.iter().enumerate() {
                let layer = first + l * 0x38;
                m.ptr(layer, animation_at(*anim));
                for (j, v) in range.iter().enumerate() {
                    m.f32(layer + 0x28 + j * 4, *v);
                }
                m.f32(layer + 0x28 + 4, range[1]);
            }
        }
    }
    m
}

fn anim(bone: &'static str, frames: u16, duration: f32) -> AnimSpec {
    AnimSpec { bone, frames, duration }
}

fn err(m: Img) -> String {
    parse(&m.res()).unwrap_err().to_string()
}

#[test]
fn track_kinds_have_names() {
    assert_eq!(kind_name(BONE_TRANSLATION), Some("boneTranslation"));
    assert_eq!(kind_name(BONE_ROTATION), Some("boneRotation"));
    assert_eq!(kind_name(BONE_SCALE), Some("boneScale"));
    assert_eq!(kind_name(0x2DEE_FADD), Some("genericControl"));
    assert_eq!(kind_name(0xF5C3_A5B6), Some("genericTranslation"));
    assert_eq!(kind_name(0x6DDE_F121), Some("cameraTranslation"));
    assert_eq!(kind_name(1), None);
}

#[test]
fn a_clip_of_one_layer_plays_its_animation_as_it_is() {
    let m =
        dictionary(&[anim("SKEL_ROOT", 4, 0.3)], &[clip("pack:/walk.clip", vec![(0.3, vec![(0, [0.1, 0.2, 2.0])])])]);
    let dict = parse(&m.res()).unwrap();
    assert_eq!(dict.animations.len(), 1);
    let c = &dict.clips[0];
    assert_eq!((c.name.as_str(), c.sequential, c.parts.len()), ("walk", false, 1));
    assert_eq!((c.parts[0].animation, c.parts[0].start, c.parts[0].end, c.parts[0].rate), (0, 0.1, 0.2, 2.0));
    let a = &dict.animations[0];
    assert_eq!((a.frames, a.duration, a.flags), (4, 0.3, 0));
    assert_eq!((a.tracks[0].bone_hash, a.tracks[0].track, a.tracks[0].format), (joaat("SKEL_ROOT"), 1, 1));
    let q = a.value(0, 1.0).unwrap();
    assert!((q[1] - 0.6).abs() < 1e-6 && (q[3] - 0.8).abs() < 1e-6, "{q:?}");
}

#[test]
fn clips_playing_the_same_animation_share_it() {
    let part = || (0.3, vec![(0, LAYER)]);
    let m = dictionary(&[anim("A", 4, 0.3)], &[clip("one", vec![part()]), clip("two", vec![part()])]);
    let dict = parse(&m.res()).unwrap();
    assert_eq!(dict.animations.len(), 1);
    assert_eq!(dict.clips.iter().map(|c| c.parts[0].animation).collect::<Vec<_>>(), [0, 0]);
}

#[test]
fn animations_no_clip_plays_follow_the_played_ones() {
    let m = dictionary(&[anim("A", 4, 0.3), anim("B", 4, 0.3)], &[clip("c", vec![(0.3, vec![(1, LAYER)])])]);
    let dict = parse(&m.res()).unwrap();
    let bones: Vec<u32> = dict.animations.iter().map(|a| a.tracks[0].bone_hash).collect();
    assert_eq!(bones, [joaat("B"), joaat("A")]);
    assert_eq!(dict.clips[0].parts[0].animation, 0);
}

#[test]
fn clips_come_sorted_and_several_parts_play_in_a_row() {
    let parts = vec![(0.3, vec![(0, LAYER)]), (0.3, vec![(0, LAYER)]), (0.3, vec![])];
    let m = dictionary(&[anim("A", 4, 0.3)], &[clip("zed", parts), clip("abc", vec![])]);
    let dict = parse(&m.res()).unwrap();
    assert_eq!(dict.clips.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["abc", "zed"]);
    assert!(dict.clips[0].parts.is_empty() && !dict.clips[0].sequential);
    assert_eq!(dict.clips[1].parts.len(), 2);
    assert!(dict.clips[1].sequential);
}

#[test]
fn layers_are_joined_at_the_finest_frame_rate_with_each_track_once() {
    let anims = [anim("A", 4, 0.3), anim("B", 7, 0.3), anim("A", 4, 0.3)];
    let both = vec![(0, [0.0, 0.3, 1.0]), (1, [0.0, 0.3, 1.0]), (2, [0.0, 0.3, 1.0])];
    let m = dictionary(&anims, &[clip("joined", vec![(0.3, both.clone())]), clip("again", vec![(0.3, both)])]);
    let dict = parse(&m.res()).unwrap();
    assert_eq!(dict.animations.len(), 1);
    let a = &dict.animations[0];
    assert_eq!(a.frames, 7);
    assert_eq!(a.tracks.iter().map(|t| t.bone_hash).collect::<Vec<_>>(), [joaat("A"), joaat("B")]);
    for c in &dict.clips {
        let p = &c.parts[0];
        assert_eq!((p.animation, p.start, p.end, p.rate), (0, 0.0, 0.3, 1.0));
    }
}

#[test]
fn a_clip_of_another_kind_is_refused_with_its_name() {
    let mut c = clip("odd", vec![]);
    c.kind = 1;
    assert_eq!(err(dictionary(&[anim("A", 2, 0.1)], &[c])), "odd: a clip of unknown kind 1");
}

#[test]
fn a_layer_of_an_unknown_animation_is_refused_with_the_clip_name() {
    let mut m = dictionary(&[anim("A", 2, 0.1)], &[clip("lost", vec![(0.1, vec![(0, LAYER)])])]);
    m.ptr(0x800, 0x1F00);
    assert_eq!(err(m), "lost: a layer without its animation");
}

#[test]
fn a_clip_that_would_need_too_many_frames_is_refused() {
    let layers = vec![(0, LAYER), (0, LAYER)];
    for duration in [1.0e5f32, -1.0] {
        let m = dictionary(&[anim("A", 3, 0.2)], &[clip("long", vec![(duration, layers.clone())])]);
        assert_eq!(err(m), "implausible clip", "{duration}");
    }
}

#[test]
fn a_number_that_is_none_is_refused() {
    let layers = vec![(0, LAYER), (0, LAYER)];
    let m = dictionary(&[anim("A", 3, 0.2)], &[clip("nan", vec![(f32::NAN, layers)])]);
    assert_eq!(err(m), "a number that is none");
    let mut m = dictionary(&[anim("A", 3, 0.2)], &[]);
    m.f32(animation_at(0) + 0x28, f32::INFINITY);
    assert_eq!(err(m), "a number that is none");
}

#[test]
fn implausible_animation_headers_are_refused() {
    let cases: [(usize, &[u8]); 5] = [
        (0x24, &[0, 0]),
        (0x58, &[0, 0]),
        (0x68, &[0x01, 0x10]),
        (0x28, &(-1.0f32).to_le_bytes()),
        (0x28, &1.0e5f32.to_le_bytes()),
    ];
    for (at, bytes) in cases {
        let mut m = dictionary(&[anim("A", 2, 0.1)], &[]);
        m.put(animation_at(0) + at, bytes);
        assert_eq!(err(m), "implausible animation", "{at:#x}");
    }
}

#[test]
fn blocks_that_hold_other_frames_than_the_animation_are_refused() {
    let mut m = dictionary(&[anim("A", 4, 0.3)], &[]);
    m.u16(animation_at(0) + 0x24, 5);
    assert_eq!(err(m), "an animation whose blocks have another number of frames");
}

#[test]
fn track_formats_are_quaternions_or_vectors() {
    let format = |f: u32| {
        let mut m = dictionary(&[anim("A", 2, 0.1)], &[]);
        m.u32(animation_at(0) + 0x140 + 8, f);
        parse(&m.res()).map(|d| d.animations[0].tracks[0].format).map_err(|e| e.to_string())
    };
    assert_eq!([format(0), format(2), format(3), format(4)], [Ok(1), Ok(0), Ok(0), Ok(0)]);
    assert_eq!(format(1), Err("a track of unknown format 1".into()));
    assert_eq!(format(7), Err("a track of unknown format 7".into()));
}

#[test]
fn tracks_are_told_apart_by_what_they_animate() {
    let read = |hash: u32| {
        let mut m = Img(vec![0; 0x20]);
        m.u32(0, 0xAAAA);
        m.u32(4, hash);
        m.u32(8, 2);
        read_track(&m.res(), BASE).unwrap()
    };
    assert_eq!(read(BONE_TRANSLATION).track, TRACK_BONE_TRANSLATION);
    assert_eq!(read(BONE_ROTATION).track, TRACK_BONE_ROTATION);
    assert_eq!(read(BONE_SCALE).track, TRACK_BONE_SCALE);
    let other = read(0x1234);
    assert_eq!((other.track, other.kind_hash, other.bone_hash, other.bone), (TRACK_OTHER, 0x1234, 0xAAAA, 0));
}

#[test]
fn a_dictionary_needs_a_zero_start_and_a_name() {
    let mut m = dictionary(&[anim("A", 2, 0.1)], &[]);
    m.put(0, &[1]);
    assert_eq!(err(m), "not a GTA VI clip dictionary");
    let mut m = dictionary(&[anim("A", 2, 0.1)], &[]);
    m.put(0x100, &[0]);
    assert_eq!(err(m), "not a GTA VI clip dictionary");
    assert!(parse(&Resource { version: 0, system: vec![0; 0x10], graphics: vec![] }).is_err());
}

#[test]
fn clip_names_are_read_from_a_pointer_or_in_place() {
    let mut m = Img(vec![0; 0x100]);
    m.ptr(0, 0x80);
    m.put(0x80, b"pack:/by_pointer.clip\0");
    assert_eq!(clip_name(&m.res(), BASE).unwrap(), "by_pointer");
    let mut m = Img(vec![0; 0x100]);
    m.put(0, b"abcdefghijklmnopqrstuvwx");
    assert_eq!(clip_name(&m.res(), BASE).unwrap(), "abcdefghijklmnopqrstuvwx");
    let mut m = Img(vec![0; 0x100]);
    m.put(0, b"in_place.clip");
    assert_eq!(clip_name(&m.res(), BASE).unwrap(), "in_place");
    assert!(clip_name(&Resource { version: 0, system: vec![0; 4], graphics: vec![] }, BASE).is_err());
}
