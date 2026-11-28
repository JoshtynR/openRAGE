use super::super::*;
use super::support::*;

fn read(kind: u16, data: &[u8], frames: usize) -> (Channel, usize) {
    let mut c = Cursor { data, pos: 0 };
    let ch = read_channel(kind, &mut c, frames).unwrap();
    (ch, c.pos)
}

fn error(kind: u16, data: &[u8], frames: usize) -> String {
    read_channel(kind, &mut Cursor { data, pos: 0 }, frames).unwrap_err().to_string()
}

#[test]
fn a_static_quaternion_derives_w() {
    let (ch, pos) = read(0, &floats(&[0.0, 0.6, 0.0]), 1);
    assert_eq!(pos, 12);
    let Channel::StaticQuaternion(q) = ch else { panic!("{ch:?}") };
    approx(q, [0.0, 0.6, 0.0, 0.8]);
    let Channel::StaticQuaternion(over) = read(0, &floats(&[1.0, 1.0, 1.0]), 1).0 else { panic!() };
    assert_eq!(over[3], 0.0);
}

#[test]
fn a_static_vector_and_a_static_float_keep_their_values() {
    let Channel::StaticVector3(v) = read(1, &floats(&[1.0, 2.0, 3.0]), 1).0 else { panic!() };
    assert_eq!(v, [1.0, 2.0, 3.0]);
    let (ch, pos) = read(2, &floats(&[7.5]), 1);
    assert!(matches!(ch, Channel::StaticFloat(v) if v == 7.5));
    assert_eq!(pos, 4);
}

#[test]
fn a_raw_float_reads_no_parameters() {
    let (ch, pos) = read(3, &[], 4);
    assert!(matches!(ch, Channel::RawFloat { bit: 0 }));
    assert_eq!(pos, 0);
    assert_eq!(ch.frame_bits(), 32);
}

#[test]
fn a_quantised_float_is_limited_to_32_bits() {
    let mut p = words(&[40]);
    p.extend(floats(&[0.5, 2.0]));
    let (ch, pos) = read(4, &p, 1);
    assert_eq!(pos, 12);
    assert!(matches!(ch, Channel::QuantizeFloat { bits: 32, quantum, offset, .. } if quantum == 0.5 && offset == 2.0));
}

#[test]
fn an_indirect_table_has_one_entry_less_than_the_frame_codes() {
    let mut p = words(&[2, 8, 1]);
    p.extend(floats(&[0.5, 10.0]));
    p.extend([1, 2, 3, 4]);
    let (ch, pos) = read(5, &p, 3);
    assert_eq!(pos, p.len());
    let Channel::IndirectQuantizeFloat { frame_bits, table, .. } = ch else { panic!("{ch:?}") };
    assert_eq!(frame_bits, 2);
    assert_eq!(table, [10.5, 11.0, 11.5]);
}

#[test]
fn a_gta_v_linear_float_decodes_its_deltas() {
    // One chunk, no offset bits, 8-bit start 50, 2-bit deltas: +1, then a delta of 4 with sign: -4.
    let mut p = words(&[5, 8 << 8 | 2 << 16]);
    p.extend(floats(&[0.5, 1.0]));
    p.extend([50, 0b1000_0101, 0b0000_0001, 0]);
    let (ch, pos) = read(6, &p, 3);
    assert_eq!(pos, p.len());
    let Channel::LinearFloat(v) = ch else { panic!("{ch:?}") };
    assert_eq!(v, [26.0, 26.5, 25.0]);
}

#[test]
fn a_linear_float_shorter_than_its_header_still_skips_the_header() {
    let mut p = words(&[0, 8 << 8]);
    p.extend(floats(&[1.0, 0.0]));
    p.extend([9, 0, 0, 0]);
    let (ch, pos) = read(6, &p, 1);
    assert_eq!(pos, 16);
    assert!(matches!(ch, Channel::LinearFloat(v) if v == [9.0]));
}

#[test]
fn cached_quaternions_start_with_index_zero() {
    for kind in [7, 8] {
        let (ch, pos) = read(kind, &[], 1);
        assert!(matches!(ch, Channel::CachedQuaternion { index: 0 }));
        assert_eq!(pos, 0);
    }
}

#[test]
fn an_rdr2_float_is_interpolated_between_chunk_starts() {
    let mut p = words(&[5, 4 | 8 << 8]);
    p.extend(floats(&[1.0, 0.0]));
    p.extend([0, 10, 20, 0]);
    let (ch, pos) = read(9, &p, 100);
    assert_eq!(pos, 20);
    let Channel::LinearFloat(v) = ch else { panic!("{ch:?}") };
    assert_eq!(v.len(), 100);
    assert_eq!([v[0], v[32], v[64], v[99]], [10.0, 15.0, 20.0, 20.0]);
}

#[test]
fn a_packed_channel_applies_quantum_and_offset() {
    let mut words9 = [0u32; 9];
    words9[0] = 100 | 0b1000 << 7 | 0b100 << 11;
    for (lane, z) in [2u32, 1, 4, 0, 3, 0, 0, 5].iter().enumerate() {
        words9[1 + lane] = *z;
    }
    words9[1] |= 3 << 3;
    let mut p = words(&[4 + 9, 7 << 8 | 1 << 16]);
    p.extend(floats(&[0.5, 1.0]));
    p.extend(words(&words9));
    let (ch, pos) = read(10, &p, 10);
    assert_eq!(pos, p.len());
    let Channel::LinearFloat(v) = ch else { panic!("{ch:?}") };
    assert_eq!(v[..3], [51.0, 51.5, 51.5]);
    assert_eq!(v[9], 49.5);
}

#[test]
fn damaged_channel_parameters_are_errors() {
    assert_eq!(error(11, &[], 1), "unknown animation channel type 11");
    assert_eq!(error(0, &floats(&[0.0, 0.0]), 1), "channel parameters truncated");
    assert_eq!(error(2, &[], 1), "channel parameters truncated");
    assert_eq!(error(4, &words(&[8]), 1), "channel parameters truncated");
    let mut p = words(&[40, 0]);
    p.extend(floats(&[0.0, 0.0]));
    assert_eq!(error(10, &p, 1), "packed channel outside the block");
}

#[test]
fn channels_say_whether_they_are_floats_and_how_wide_their_frames_are() {
    let float = |c: Channel| (c.is_float(), c.frame_bits());
    assert_eq!(float(Channel::StaticFloat(1.0)), (true, 0));
    assert_eq!(float(Channel::RawFloat { bit: 0 }), (true, 32));
    assert_eq!(float(Channel::QuantizeFloat { bit: 0, bits: 5, quantum: 1.0, offset: 0.0 }), (true, 5));
    assert_eq!(float(Channel::IndirectQuantizeFloat { bit: 0, frame_bits: 3, table: vec![] }), (true, 3));
    assert_eq!(float(Channel::LinearFloat(vec![])), (true, 0));
    assert_eq!(float(Channel::StaticVector3([0.0; 3])), (false, 0));
    assert_eq!(float(Channel::StaticQuaternion([0.0; 4])), (false, 0));
    assert_eq!(float(Channel::CachedQuaternion { index: 0 }), (false, 0));
}

#[test]
fn only_packed_channels_have_a_bit_position() {
    let mut raw = Channel::RawFloat { bit: 0 };
    raw.set_bit(12);
    assert!(matches!(raw, Channel::RawFloat { bit: 12 }));
    let mut fixed = Channel::StaticFloat(1.0);
    fixed.set_bit(12);
    assert!(matches!(fixed, Channel::StaticFloat(v) if v == 1.0));
}

#[test]
fn a_float_is_read_from_the_frames_bit_field() {
    let data = [0x00, 0x00, 0x80, 0x3F, 7, 9];
    assert_eq!(Channel::RawFloat { bit: 0 }.float(&data, 0, 0), 1.0);
    let quantised = Channel::QuantizeFloat { bit: 4, bits: 4, quantum: 0.5, offset: 1.0 };
    assert_eq!(quantised.float(&[0x70], 0, 0), 4.5);
    assert_eq!(quantised.float(&[0, 0x70], 1, 8), 4.5);
    let table = Channel::IndirectQuantizeFloat { bit: 0, frame_bits: 2, table: vec![5.0, 6.0] };
    assert_eq!(table.float(&[0b01], 0, 0), 6.0);
    assert_eq!(table.float(&[0b10], 0, 0), 0.0);
    assert_eq!(Channel::StaticFloat(3.0).float(&[], 5, 0), 3.0);
    assert_eq!(Channel::StaticVector3([1.0; 3]).float(&[], 0, 0), 0.0);
}

#[test]
fn a_linear_channel_holds_its_last_value() {
    let linear = Channel::LinearFloat(vec![1.0, 2.0]);
    assert_eq!([0, 1, 7].map(|f| linear.float(&[], f, 0)), [1.0, 2.0, 2.0]);
    assert_eq!(Channel::LinearFloat(vec![]).float(&[], 0, 0), 0.0);
}

#[test]
fn a_value_is_composed_from_slots_in_order() {
    let none: [Option<Channel>; 0] = [];
    assert_eq!(evaluate(&none, &[], 0, 0), [0.0, 0.0, 0.0, 1.0]);
    let floats = [1.0, 2.0, 3.0, 4.0, 5.0].map(|v| Some(Channel::StaticFloat(v)));
    assert_eq!(evaluate(&floats, &[], 0, 0), [1.0, 2.0, 3.0, 4.0]);
    let mixed = [Some(Channel::StaticVector3([1.0, 2.0, 3.0])), Some(Channel::StaticFloat(9.0))];
    assert_eq!(evaluate(&mixed, &[], 0, 0), [1.0, 2.0, 3.0, 9.0]);
    let quaternion = [Some(Channel::StaticQuaternion([0.0, 0.0, 0.6, 0.8])), Some(Channel::StaticFloat(9.0))];
    assert_eq!(evaluate(&quaternion, &[], 0, 0), [0.0, 0.0, 0.6, 0.8]);
    let gaps = [None, Some(Channel::StaticFloat(2.0))];
    assert_eq!(evaluate(&gaps, &[], 0, 0), [2.0, 0.0, 0.0, 1.0]);
}

#[test]
fn a_cached_component_goes_where_its_index_says() {
    let slots = |index| {
        vec![
            Some(Channel::StaticFloat(0.0)),
            Some(Channel::StaticFloat(0.6)),
            Some(Channel::StaticFloat(0.0)),
            Some(Channel::CachedQuaternion { index }),
        ]
    };
    approx(evaluate(&slots(0), &[], 0, 0), [0.8, 0.0, 0.6, 0.0]);
    approx(evaluate(&slots(1), &[], 0, 0), [0.0, 0.8, 0.6, 0.0]);
    approx(evaluate(&slots(9), &[], 0, 0), [0.0, 0.6, 0.0, 0.8]);
}

#[test]
fn a_cached_channel_is_ignored_when_all_four_floats_are_stored() {
    let mut slots: Vec<Option<Channel>> = [0.1, 0.2, 0.3, 0.4].map(|v| Some(Channel::StaticFloat(v))).into();
    slots.push(Some(Channel::CachedQuaternion { index: 3 }));
    assert_eq!(evaluate(&slots, &[], 0, 0), [0.1, 0.2, 0.3, 0.4]);
}

#[test]
fn normalising_a_zero_quaternion_gives_identity() {
    assert_eq!(normalize([0.0; 4]), [0.0, 0.0, 0.0, 1.0]);
    approx(normalize([0.0, 3.0, 0.0, 4.0]), [0.0, 0.6, 0.0, 0.8]);
}

#[test]
fn channels_are_grouped_by_sequence_and_slot() {
    let channels =
        vec![(1, 2, Channel::StaticFloat(2.0)), (0, 0, Channel::StaticFloat(1.0)), (1, 0, Channel::StaticFloat(3.0))];
    let groups = group(channels);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].len(), 1);
    assert_eq!(groups[1].len(), 3);
    assert!(groups[1][1].is_none());
    assert!(group(Vec::new()).is_empty());
}
