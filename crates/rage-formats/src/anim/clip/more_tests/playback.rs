use super::super::*;
use super::support::approx;

fn track(format: u8) -> BoneTrack {
    BoneTrack { bone: 1, format, track: format, ..Default::default() }
}

fn animation(format: u8, frames: &[[f32; 4]], duration: f32) -> Animation {
    Animation::from_frames(frames.len(), duration, vec![track(format)], vec![frames.to_vec()])
}

fn part(animation: usize, start: f32, end: f32, rate: f32) -> ClipPart {
    ClipPart { animation, start, end, rate }
}

fn clip(sequential: bool, parts: Vec<ClipPart>) -> Clip {
    Clip { name: "c".into(), parts, sequential }
}

#[test]
fn an_empty_animation_has_one_frame_and_no_values() {
    let a = Animation::empty();
    assert_eq!((a.frames, a.frames_per_block, a.duration, a.flags), (1, 1, 0.0, 0));
    assert!(a.value(0, 0.0).is_none());
    assert!(a.block_frames().is_empty());
}

#[test]
fn from_frames_makes_one_block_of_at_least_one_frame() {
    let a = Animation::from_frames(0, 1.0, vec![track(0)], vec![vec![[1.0; 4]]]);
    assert_eq!((a.frames, a.frames_per_block), (1, 1));
    assert_eq!(a.block_frames(), [1]);
}

#[test]
fn vectors_are_interpolated_linearly_and_the_frame_is_clamped() {
    let a = animation(0, &[[0.0; 4], [10.0, 20.0, 0.0, 0.0], [20.0, 20.0, 0.0, 0.0]], 2.0);
    assert_eq!(a.value(0, 0.5), Some([5.0, 10.0, 0.0, 0.0]));
    assert_eq!(a.value(0, 1.0), Some([10.0, 20.0, 0.0, 0.0]));
    assert_eq!(a.value(0, -4.0), Some([0.0; 4]));
    assert_eq!(a.value(0, 99.0), Some([20.0, 20.0, 0.0, 0.0]));
    assert!(a.value(1, 0.0).is_none());
}

#[test]
fn quaternions_take_the_short_way_round_and_stay_normalised() {
    let a = animation(1, &[[0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, -1.0]], 1.0);
    approx(a.value(0, 0.5).unwrap(), [0.0, 0.0, 0.0, 1.0]);
    let b = animation(1, &[[0.0, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 0.0]], 1.0);
    let q = b.value(0, 0.5).unwrap();
    let h = std::f32::consts::FRAC_1_SQRT_2;
    approx(q, [0.0, h, 0.0, h]);
}

#[test]
fn frames_of_overlapping_blocks_are_counted_without_the_repeated_one() {
    let block = |base: f32, n: usize| Block { frames: n, values: vec![(0..n).map(|i| [base + i as f32; 4]).collect()] };
    let a = Animation {
        flags: 0,
        frames: 7,
        frames_per_block: 4,
        duration: 1.0,
        tracks: vec![track(0)],
        blocks: vec![block(0.0, 4), block(10.0, 4)],
    };
    let at = |f: usize| a.frame_value(0, f).unwrap()[0];
    assert_eq!([0, 1, 2].map(at), [0.0, 1.0, 2.0]);
    assert_eq!([3, 4, 5, 6].map(at), [10.0, 11.0, 12.0, 13.0]);
    assert_eq!(at(40), 13.0);
    assert_eq!(a.block_frames(), [4, 4]);
    assert!(a.frame_value(1, 0).is_none());
    assert!(Animation::empty().frame_value(0, 0).is_none());
}

#[test]
fn the_frame_follows_the_time_over_the_duration() {
    let a = animation(0, &[[0.0; 4], [1.0; 4], [2.0; 4], [3.0; 4], [4.0; 4]], 2.0);
    assert_eq!(a.frame_at(0.0), 0.0);
    assert_eq!(a.frame_at(1.0), 2.0);
    assert_eq!(a.frame_at(5.0), 4.0);
    assert_eq!(a.frame_at(-1.0), 0.0);
    assert_eq!(animation(0, &[[0.0; 4]; 3], 0.0).frame_at(1.0), 0.0);
    assert_eq!(animation(0, &[[0.0; 4]], 1.0).frame_at(1.0), 0.0);
}

#[test]
fn a_part_lasts_its_range_over_its_rate() {
    assert_eq!(part(0, 1.0, 5.0, 2.0).duration(), 2.0);
    assert_eq!(part(0, 5.0, 1.0, 1.0).duration(), 0.0);
    assert!((part(0, 0.0, 1.0, 0.0).duration() - 1000.0).abs() < 0.01);
}

#[test]
fn a_plain_clip_lasts_as_long_as_its_longest_part_and_plays_the_first() {
    let c = clip(false, vec![part(0, 0.0, 2.0, 1.0), part(1, 0.0, 6.0, 1.0)]);
    assert_eq!(c.duration(), 6.0);
    let (i, p, t) = c.part_at(1.5).unwrap();
    assert_eq!((i, p.animation, t), (0, 0, 1.5));
    let fast = clip(false, vec![part(0, 1.0, 5.0, 2.0)]);
    assert_eq!(fast.part_at(1.0).unwrap().2, 3.0);
    assert!(clip(false, vec![]).part_at(0.0).is_none());
    assert_eq!(clip(false, vec![]).duration(), 0.0);
}

#[test]
fn a_sequential_clip_plays_its_parts_in_a_row() {
    let c = clip(true, vec![part(0, 0.0, 2.0, 1.0), part(1, 10.0, 14.0, 2.0)]);
    assert_eq!(c.duration(), 4.0);
    assert_eq!(c.part_at(1.0).map(|(i, _, t)| (i, t)), Some((0, 1.0)));
    assert_eq!(c.part_at(3.0).map(|(i, _, t)| (i, t)), Some((1, 12.0)));
    assert_eq!(c.part_at(-5.0).map(|(i, _, t)| (i, t)), Some((0, 0.0)));
    assert_eq!(c.part_at(100.0).map(|(i, _, t)| (i, t)), Some((1, 14.0)));
    assert!(clip(true, vec![]).part_at(0.0).is_none());
}

#[test]
fn joining_shifts_animation_indices_and_keeps_names_without_a_section_number() {
    let dict = |names: &[&str], animations: usize| ClipDictionary {
        clips: names
            .iter()
            .enumerate()
            .map(|(i, n)| clip_named(n, vec![part(i, 0.0, 1.0, 1.0)]))
            .chain(std::iter::once(clip_named("empty-0", vec![])))
            .collect(),
        animations: (0..animations).map(|_| Animation::empty()).collect(),
    };
    let joined = join_sections(vec![dict(&["a-0", "solo", "x-y"], 2), dict(&["a-1", "x-y"], 3)]);
    assert_eq!(joined.animations.len(), 5);
    let names: Vec<&str> = joined.clips.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["a", "solo", "x-y"]);
    assert_eq!(joined.clips[0].parts.iter().map(|p| p.animation).collect::<Vec<_>>(), [0, 2]);
    assert_eq!(joined.clips[2].parts.iter().map(|p| p.animation).collect::<Vec<_>>(), [2, 3]);
    assert!(joined.clips.iter().all(|c| c.sequential));
    assert!(join_sections(vec![]).clips.is_empty());
}

fn clip_named(name: &str, parts: Vec<ClipPart>) -> Clip {
    Clip { name: name.into(), parts, sequential: false }
}
