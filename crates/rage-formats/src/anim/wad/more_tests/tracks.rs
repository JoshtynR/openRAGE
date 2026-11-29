use super::super::*;
use super::support::*;

#[test]
fn four_float_channels_make_normalised_quaternions() {
    let mut m = Img::new();
    let chans = channels_of(&mut m, &[[0.0, 0.0, 3.0, 4.0], [0.0; 4]]);
    m.group(0x100, &chans);
    m.track(0x40, (1, 0x1A1, 0), &[0x100]);
    let (track, v) = values_of(m, 0x40, 3).unwrap();
    assert_eq!((track.bone, track.format, track.track), (0x1A1, 1, 1));
    assert_eq!(v, [[0.0, 0.0, 0.6, 0.8], [0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0]]);
}

#[test]
fn three_float_channels_make_vectors() {
    let mut m = Img::new();
    let chans = channels_of(&mut m, &[[1.0, 2.0, 3.0, 9.0]]);
    m.group(0x100, &chans[..3]);
    m.track(0x40, (0, 7, 0), &[0x100]);
    let (track, v) = values_of(m, 0x40, 2).unwrap();
    assert_eq!((track.bone, track.format, track.track), (7, 0, 0));
    assert_eq!(v, [[1.0, 2.0, 3.0, 0.0]; 2]);
}

#[test]
fn constant_channels_hold_a_quaternion_or_a_vector() {
    let mut m = Img::new();
    m.u8(0x105, 9);
    m.ptr(0x108, 0x180);
    [0.0, 0.0, 0.6, 0.8].iter().enumerate().for_each(|(i, v)| m.f32(0x180 + i * 4, *v));
    m.group(0x40, &[0x100]);
    m.track(0x60, (1, 1, 0), &[0x40]);
    assert_eq!(values_of(m, 0x60, 2).unwrap().1, [[0.0, 0.0, 0.6, 0.8]; 2]);
    let mut m = Img::new();
    m.u8(0x105, 13);
    m.ptr(0x108, 0x180);
    [4.0, 5.0, 6.0].iter().enumerate().for_each(|(i, v)| m.f32(0x180 + i * 4, *v));
    m.group(0x40, &[0x100]);
    m.track(0x60, (5, 1, 0), &[0x40]);
    assert_eq!(values_of(m, 0x60, 2).unwrap().1, [[4.0, 5.0, 6.0, 0.0]; 2]);
}

#[test]
fn a_constant_of_the_wrong_shape_skips_the_track() {
    let mut m = Img::new();
    m.u8(0x105, 13);
    m.ptr(0x108, 0x180);
    m.group(0x40, &[0x100]);
    m.track(0x60, (1, 1, 0), &[0x40]);
    assert!(values_of(m, 0x60, 2).is_none());
}

#[test]
fn tracks_of_other_kinds_and_other_channel_counts_are_skipped() {
    let mut m = Img::new();
    m.group(0x40, &[]);
    m.track(0x60, (2, 1, 0), &[0x40]);
    m.track(0xC0, (0, 1, 0), &[0x40]);
    let r = m.res();
    assert!(track_values(&r, 0x5000_0060, 2).unwrap().is_none());
    assert!(track_values(&r, 0x5000_00C0, 2).unwrap().is_none());
}

#[test]
fn light_and_field_of_view_tracks_are_floats_kept_as_vectors() {
    let mut m = Img::new();
    m.constant(0x100, 55.0);
    m.group(0x40, &[0x100]);
    m.track(0x60, (136, 3, 0), &[0x40]);
    m.track(0xC0, (TRACK_LIGHT_INTENSITY, 3, 0), &[0x40]);
    let r = m.res();
    let (fov, v) = track_values(&r, 0x5000_0060, 2).unwrap().unwrap();
    assert_eq!((fov.track, fov.format, fov.bone), (TRACK_CAMERA_FOV, 0, 3));
    assert_eq!(v, [[55.0, 0.0, 0.0, 0.0]; 2]);
    let (light, _) = track_values(&r, 0x5000_00C0, 2).unwrap().unwrap();
    assert_eq!((light.track, light.format), (TRACK_LIGHT_INTENSITY, 0));
}

#[test]
fn a_float_track_with_two_channels_is_skipped() {
    let mut m = Img::new();
    m.constant(0x100, 1.0);
    m.group(0x40, &[0x100, 0x100]);
    m.track(0x60, (TRACK_LIGHT_RANGE, 3, 0), &[0x40]);
    assert!(values_of(m, 0x60, 2).is_none());
}

#[test]
fn more_than_four_channels_count_as_four() {
    let mut m = Img::new();
    let chans = channels_of(&mut m, &[[0.0, 0.0, 0.0, 2.0]]);
    m.group(0x100, &chans);
    m.u32(0x100 + 0x14, 6);
    m.track(0x40, (1, 1, 0), &[0x100]);
    assert_eq!(values_of(m, 0x40, 1).unwrap().1, [[0.0, 0.0, 0.0, 1.0]]);
}

#[test]
fn a_track_in_blocks_needs_a_stride() {
    let mut m = Img::new();
    m.group(0x100, &[]);
    m.track(0x40, (0, 1, 0), &[0x100, 0x100]);
    assert_eq!(error(read_layout(&m.res(), 0x5000_0040)), "track in 2 blocks of 0 frames");
    let mut m = Img::new();
    m.track(0x40, (0, 1, 3), &[]);
    m.u16(0x4C, 5000);
    assert_eq!(error(read_layout(&m.res(), 0x5000_0040)), "track in 5000 blocks of 3 frames");
    let mut m = Img::new();
    m.track(0x40, (0, 1, 0), &[]);
    let layout = read_layout(&m.res(), 0x5000_0040).unwrap();
    assert_eq!((layout.stride, layout.blocks), (0, 1));
}

#[test]
fn blocks_are_joined_without_repeating_their_shared_frame() {
    let mut m = Img::new();
    let t = blocks_of(&mut m, 2, &[3, 3, 2]);
    let (_, v) = values_of(m, t, 7).unwrap();
    let x: Vec<f32> = v.iter().map(|f| f[0]).collect();
    assert_eq!(x, [0.0, 1.0, 2.0, 101.0, 102.0, 201.0, 201.0]);
}

#[test]
fn blocks_beyond_the_frame_count_are_not_read() {
    let mut m = Img::new();
    let t = blocks_of(&mut m, 2, &[3, 3]);
    m.ptr(0x40 + 0x20 + 4, 0x9000);
    let (_, v) = values_of(m, t, 2).unwrap();
    assert_eq!(v.len(), 2);
}

#[test]
fn a_track_shorter_than_its_frames_holds_its_last_value() {
    let mut m = Img::new();
    let t = blocks_of(&mut m, 0, &[2]);
    let (_, v) = values_of(m, t, 5).unwrap();
    assert_eq!(v.iter().map(|f| f[0]).collect::<Vec<_>>(), [0.0, 1.0, 1.0, 1.0, 1.0]);
}
