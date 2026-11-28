use super::super::*;
use super::support::*;

fn read(spec: &BlockSpec, tracks: usize, layout: Layout) -> Result<Block, ResourceError> {
    let (res, ptr) = with_block(spec);
    read_block(&res, ptr, tracks, layout)
}

fn error(spec: &BlockSpec, tracks: usize, layout: Layout) -> String {
    read(spec, tracks, layout).unwrap_err().to_string()
}

fn rotation_block(layout: Layout) -> BlockSpec {
    let kinds = layout_kinds(layout);
    let channels = vec![quantised(0, 0, 0.1), quantised(0, 1, 0.1), quantised(0, 2, 0.1), ch(7, 0, 3, vec![])];
    BlockSpec::new(kinds, channels).frames(2, 4, &[0, 0, 0, 0, 3, 0, 4, 0])
}

fn layout_kinds(layout: Layout) -> usize {
    match layout {
        Layout::GtaV => 9,
        Layout::Rdr2 => 10,
        Layout::GtaVi => 11,
    }
}

#[test]
fn a_rotation_is_packed_floats_and_a_cached_w() {
    let block = read(&rotation_block(Layout::GtaV), 1, Layout::GtaV).unwrap();
    assert_eq!(block.frames, 2);
    approx(block.values[0][0], [0.0, 0.0, 0.0, 1.0]);
    approx(block.values[0][1], [0.3, 0.0, 0.4, 0.866_025_4]);
}

#[test]
fn rdr2_always_puts_the_derived_component_last() {
    let mut spec = rotation_block(Layout::Rdr2);
    spec.channels[3].slot = 1;
    let block = read(&spec, 1, Layout::Rdr2).unwrap();
    approx(block.values[0][1], [0.3, 0.0, 0.4, 0.866_025_4]);
    let mut gta_spec = rotation_block(Layout::GtaV);
    gta_spec.channels[3].slot = 1;
    let gta = read(&gta_spec, 1, Layout::GtaV).unwrap();
    approx(gta.values[0][1], [0.3, 0.866_025_4, 0.0, 0.4]);
}

#[test]
fn every_track_gets_values_and_unlisted_tracks_keep_the_identity() {
    let mut p = floats(&[1.0, 2.0, 3.0]);
    let spec = BlockSpec::new(9, vec![ch(1, 1, 0, std::mem::take(&mut p))]).frames(3, 0, &[]);
    let block = read(&spec, 3, Layout::GtaV).unwrap();
    assert_eq!(block.values.len(), 3);
    assert_eq!(block.values[1], vec![[1.0, 2.0, 3.0, 1.0]; 3]);
    assert_eq!(block.values[0], vec![[0.0, 0.0, 0.0, 1.0]; 3]);
    assert_eq!(block.values[2], block.values[0]);
}

#[test]
fn channels_of_sequences_beyond_the_tracks_are_dropped() {
    let spec = BlockSpec::new(9, vec![ch(2, 4, 0, floats(&[5.0]))]).frames(1, 0, &[]);
    let block = read(&spec, 2, Layout::GtaV).unwrap();
    assert_eq!(block.values, vec![vec![[0.0, 0.0, 0.0, 1.0]]; 2]);
}

#[test]
fn raw_floats_follow_each_other_within_a_frame() {
    let channels = vec![ch(3, 0, 0, vec![]), ch(3, 0, 1, vec![])];
    let data = floats(&[1.0, 2.0, 3.0, 4.0]);
    let block = read(&BlockSpec::new(9, channels).frames(2, 8, &data), 1, Layout::GtaV).unwrap();
    assert_eq!(block.values[0], [[1.0, 2.0, 0.0, 1.0], [3.0, 4.0, 0.0, 1.0]]);
}

#[test]
fn channels_of_more_than_four_items_per_kind_are_padded_in_the_list() {
    let channels: Vec<Ch> = (0..5).map(|i| ch(2, i, 0, floats(&[i as f32 + 1.0]))).collect();
    let block = read(&BlockSpec::new(9, channels).frames(1, 0, &[]), 5, Layout::GtaV).unwrap();
    let first: Vec<f32> = block.values.iter().map(|v| v[0][0]).collect();
    assert_eq!(first, [1.0, 2.0, 3.0, 4.0, 5.0]);
}

#[test]
fn a_block_outside_the_resource_is_an_error() {
    let (res, _) = with_block(&BlockSpec::new(9, vec![]));
    assert!(matches!(read_block(&res, BASE + 0xFF0, 1, Layout::GtaV), Err(ResourceError::OutOfBounds { .. })));
    assert!(read_block(&res, 0x20, 1, Layout::GtaV).is_err());
}

#[test]
fn a_channel_list_beyond_the_data_is_an_error() {
    let (mut res, ptr) = with_block(&BlockSpec::new(9, vec![]));
    res.system[0x20 + 0x16] = 4;
    res.system[0x20 + 0x19] = 0x10;
    assert_eq!(read_block(&res, ptr, 1, Layout::GtaV).unwrap_err().to_string(), "channel list outside the block");
}

#[test]
fn a_channel_item_beyond_the_data_is_an_error() {
    let (mut res, ptr) = with_block(&BlockSpec::new(9, vec![]));
    res.system[0x20 + 0x04] = 18;
    res.system[0x20 + 0x20] = 1;
    assert_eq!(read_block(&res, ptr, 1, Layout::GtaV).unwrap_err().to_string(), "channel item outside the block");
}

#[test]
fn channel_parameters_cut_off_by_the_data_are_an_error() {
    let mut huge = words(&[2, 8, 1000]);
    huge.extend(floats(&[1.0, 0.0]));
    let channels = vec![ch(5, 0, 0, huge), ch(6, 1, 0, vec![])];
    let spec = BlockSpec::new(9, channels).frames(1, 0, &[]);
    assert_eq!(error(&spec, 2, Layout::GtaV), "channel parameters truncated");
}

fn gta6(channels: Vec<Ch>, frames: usize, frame_len: usize) -> BlockSpec {
    BlockSpec::new(11, channels).frames(frames, frame_len, &[])
}

#[test]
fn a_gta_vi_block_must_name_eleven_kinds() {
    let spec = gta6(vec![ch(2, 0, 0, floats(&[1.0]))], 1, 0);
    assert!(read(&spec, 1, Layout::GtaVi).is_ok());
    let (mut res, ptr) = with_block(&spec);
    res.system[0x20 + 0x1E] = 10;
    let err = read_block(&res, ptr, 1, Layout::GtaVi).unwrap_err().to_string();
    assert_eq!(err, "a block with an unknown number of channel kinds");
}

#[test]
fn a_gta_vi_block_must_cover_its_tracks_and_fill_its_frames() {
    let one = || gta6(vec![ch(2, 0, 0, floats(&[1.0]))], 1, 0);
    let fit = "a block whose channels do not fit its tracks";
    assert_eq!(error(&one(), 2, Layout::GtaVi), fit);
    assert_eq!(error(&gta6(vec![ch(2, 0, 0, floats(&[1.0]))], 1, 4), 1, Layout::GtaVi), fit);
    assert_eq!(error(&gta6(vec![ch(2, 3, 0, floats(&[1.0]))], 1, 0), 1, Layout::GtaVi), fit);
    let mut spec = one();
    spec.channels[0].params.extend([0; 4]);
    assert_eq!(error(&spec, 1, Layout::GtaVi), fit);
    let raw = gta6(vec![ch(3, 0, 0, vec![])], 1, 4);
    assert!(read(&raw, 1, Layout::GtaVi).is_ok());
}

#[test]
fn gta_vi_refuses_the_kinds_it_has_not_been_seen_to_use() {
    for kind in [6, 9] {
        let spec = gta6(vec![ch(kind, 0, 0, vec![0; 16])], 1, 0);
        assert_eq!(error(&spec, 1, Layout::GtaVi), format!("channels of kind {kind}, which are not known in GTA VI"));
    }
}
