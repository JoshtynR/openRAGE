use super::super::*;
use super::support::*;

#[test]
fn raw_floats_repeat_their_last_value_past_the_end() {
    let mut m = Img::new();
    m.raw(0x100, &[1.0, 2.5]);
    assert_eq!(float_channel(&m.res(), 0x5000_0100, 4).unwrap(), [1.0, 2.5, 2.5, 2.5]);
}

#[test]
fn a_constant_float_fills_every_frame() {
    let mut m = Img::new();
    m.constant(0x100, -3.0);
    assert_eq!(float_channel(&m.res(), 0x5000_0100, 3).unwrap(), [-3.0; 3]);
}

#[test]
fn quantised_floats_are_unpacked_scaled_and_offset() {
    let mut m = Img::new();
    m.quantised(0x100, 5, 4, (0.5, 10.0), &pack(5, &[1, 30, 17, 4]));
    let v = float_channel(&m.res(), 0x5000_0100, 6).unwrap();
    assert_eq!(v, [10.5, 25.0, 18.5, 12.0, 12.0, 12.0]);
}

#[test]
fn quantised_values_are_read_across_byte_boundaries() {
    let raw = pack(13, &[0x1ABC & 0x1FFF, 0x0123, 0x1FFF]);
    assert_eq!([0, 1, 2].map(|i| quantised_value(&raw, 13, i)), [0x1ABC, 0x0123, 0x1FFF]);
    assert_eq!(quantised_value(&[0xFF], 12, 1), 0, "past the data reads zero");
    assert_eq!(quantised_value(&[0xFF; 8], 32, 1), 0xFFFF_FFFF);
}

#[test]
fn channels_with_impossible_parameters_are_errors() {
    let mut m = Img::new();
    m.raw(0x100, &[]);
    assert_eq!(error(float_channel(&m.res(), 0x5000_0100, 2)), "raw channel with 0 values");
    for (bits, count, text) in [(0, 3, "0 bits, 3 values"), (33, 3, "33 bits, 3 values"), (8, 0, "8 bits, 0 values")] {
        let mut m = Img::new();
        m.quantised(0x100, bits, count, (1.0, 0.0), &[]);
        assert_eq!(error(float_channel(&m.res(), 0x5000_0100, 2)), format!("quantised channel: {text}"));
    }
    let mut m = Img::new();
    m.u8(0x105, 7);
    assert_eq!(error(float_channel(&m.res(), 0x5000_0100, 2)), "channel type 7 where a float was expected");
}

#[test]
fn a_channel_pointing_outside_the_resource_is_an_error() {
    let mut m = Img::new();
    m.raw(0x100, &[1.0]);
    m.u32(0x108, S + 0x9000);
    assert!(float_channel(&m.res(), 0x5000_0100, 1).is_err());
    let mut q = Img::new();
    q.quantised(0x100, 32, 0x8000, (1.0, 0.0), &[]);
    assert!(float_channel(&q.res(), 0x5000_0100, 1).is_err());
}

#[test]
fn track_kinds_say_whether_they_hold_rotations() {
    for kind in [0, 5, 7, 136, 139, 140, 141, 142, 143] {
        assert_eq!(is_rotation_kind(kind), Some(false), "{kind}");
    }
    for kind in [1, 6, 8] {
        assert_eq!(is_rotation_kind(kind), Some(true), "{kind}");
    }
    for kind in [2, 3, 4, 9, 128, 135, 137, 255] {
        assert_eq!(is_rotation_kind(kind), None, "{kind}");
    }
}
