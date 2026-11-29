use super::super::{BcpackError, distance, known, lane_widths, tables, unpack};
use super::encoder::{interleave, payload, piece, quality_for};

/// The packed chunk of `mode` whose lanes decode to the given symbols.
fn chunk(mode: u8, lanes: &[Vec<u32>]) -> Vec<u8> {
    let widths = lane_widths(mode).unwrap();
    let streams: Vec<Vec<u8>> = lanes
        .iter()
        .zip(widths)
        .map(|(symbols, &w)| {
            let q = quality_for(symbols, usize::from(w));
            piece(&payload(symbols, usize::from(w), q).unwrap(), q, 0)
        })
        .collect();
    interleave(&streams)
}

/// Lanes of one symbol each, all zero except those given.
fn single(mode: u8, set: &[(usize, u32)]) -> Vec<Vec<u32>> {
    let mut lanes = vec![vec![0u32]; lane_widths(mode).unwrap().len()];
    for &(lane, symbol) in set {
        lanes[lane] = vec![symbol];
    }
    lanes
}

fn bc1_indices(quadrants: [usize; 4]) -> [u8; 4] {
    let q = |i: usize| tables::BC1_QUADRANT[quadrants[i]];
    [
        (q(0) & 15) | (q(1) & 15) << 4,
        (q(0) >> 4) | (q(1) >> 4) << 4,
        (q(2) & 15) | (q(3) & 15) << 4,
        (q(2) >> 4) | (q(3) >> 4) << 4,
    ]
}

fn rows(pairs: &[(u8, u8)], symbols: [(usize, usize); 4]) -> [u8; 6] {
    let mut bits = 0u64;
    for (r, (left, right)) in symbols.into_iter().enumerate() {
        let (l, rr) = (pairs[left], pairs[right]);
        bits |= (u64::from(l.0) | u64::from(l.1) << 3 | u64::from(rr.0) << 6 | u64::from(rr.1) << 9) << (12 * r);
    }
    bits.to_le_bytes()[..6].try_into().unwrap()
}

#[test]
fn a_bc1_block_is_rebuilt_from_its_lanes() {
    let lanes = single(1, &[(2, 2), (3, 4), (4, 6), (5, 8), (6, 10), (7, 12), (9, 1), (10, 2), (11, 3)]);
    let got = unpack(&chunk(1, &lanes), 1, 8).unwrap();
    let mut want = vec![0x43, 0x08, 0xA6, 0x20];
    want.extend(bc1_indices([0, 1, 2, 3]));
    assert_eq!(got, want);
}

#[test]
fn bc1_endpoints_are_differences_to_an_earlier_block_or_the_built_in_history() {
    // One block back at block 0: entry 255 of the built-in history.
    let lanes = single(1, &[(0, 2)]);
    let got = unpack(&chunk(1, &lanes), 1, 8).unwrap();
    assert_eq!(known(&tables::BC1_HISTORY, 255), Some([0, 0, 1, 0, 0, 0]));
    assert_eq!(got[..4], [0x01, 0x00, 0x00, 0x00]);
}

#[test]
fn bc1_blocks_can_build_on_the_block_before() {
    let lanes: Vec<Vec<u32>> = {
        let mut l = single(1, &[]);
        l[0] = vec![0, 2];
        l[2] = vec![2, 2];
        l[1] = vec![0, 0];
        for lane in l.iter_mut().skip(3) {
            *lane = vec![0, 0];
        }
        l
    };
    let got = unpack(&chunk(1, &lanes), 1, 16).unwrap();
    assert_eq!(got[..2], [0x00, 0x08]);
    assert_eq!(got[8..10], [0x00, 0x10], "the second block adds one more to the first endpoint's red");
}

#[test]
fn a_history_entry_nobody_knows_is_named() {
    let (v, entry) = (1..256u32)
        .map(|v| (v, 256usize.wrapping_sub(distance(v))))
        .find(|&(v, e)| distance(v) > 0 && e < 256 && known(&tables::BC4_HISTORY, e).is_none())
        .expect("an unknown entry");
    let lanes = single(4, &[(0, v)]);
    assert_eq!(unpack(&chunk(4, &lanes), 4, 8), Err(BcpackError::History(entry)));
}

#[test]
fn a_nonzero_second_lane_is_damaged() {
    let lanes = single(1, &[(1, 1)]);
    assert_eq!(unpack(&chunk(1, &lanes), 1, 8), Err(BcpackError::Damaged("the second lane is not empty".into())));
}

#[test]
fn a_bc4_block_is_rebuilt_from_its_lanes() {
    let lanes = single(4, &[(2, 2), (3, 3), (4, 5), (5, 6), (6, 7), (7, 8), (8, 9), (9, 10), (10, 11), (11, 12)]);
    let got = unpack(&chunk(4, &lanes), 4, 8).unwrap();
    let mut want = vec![129, 126];
    want.extend(rows(&tables::BC4_PAIR, [(5, 6), (7, 8), (9, 10), (11, 12)]));
    assert_eq!(got, want);
}

#[test]
fn a_bc4_block_without_a_reference_starts_from_mid_grey() {
    let got = unpack(&chunk(4, &single(4, &[])), 4, 8).unwrap();
    let mut want = vec![128, 128];
    want.extend(rows(&tables::BC4_PAIR, [(0, 0); 4]));
    assert_eq!(got, want);
}

#[test]
fn bc3_blocks_have_alpha_and_colour_parts() {
    let lanes: Vec<Vec<u32>> = vec![vec![0, 0]; 12];
    let got = unpack(&chunk(3, &lanes), 3, 16).unwrap();
    let mut want = vec![128, 128];
    want.extend(rows(&tables::BC3_ALPHA_PAIR, [(0, 0); 4]));
    want.extend([0, 0, 0, 0]);
    let q = tables::BC3_COLOUR_QUADRANT[0];
    want.extend([
        (q & 15) | (q & 15) << 4,
        (q >> 4) | (q >> 4) << 4,
        (q & 15) | (q & 15) << 4,
        (q >> 4) | (q >> 4) << 4,
    ]);
    assert_eq!(got, want);
}

#[test]
fn bc5_blocks_have_two_channels() {
    let lanes: Vec<Vec<u32>> = vec![vec![0, 0]; 12];
    let got = unpack(&chunk(5, &lanes), 5, 16).unwrap();
    let mut want = Vec::new();
    for _ in 0..2 {
        want.extend([128, 128]);
        want.extend(rows(&tables::BC5_PAIR, [(0, 0); 4]));
    }
    assert_eq!(got, want);
}

#[test]
fn sizes_that_are_not_whole_blocks_are_damaged() {
    for (mode, size) in [(1, 12), (4, 4), (3, 8), (5, 24)] {
        assert_eq!(
            unpack(&[], mode, size),
            Err(BcpackError::Damaged("the unpacked size is not whole blocks".into())),
            "mode {mode} size {size}"
        );
    }
}

#[test]
fn a_mode_without_a_reader_is_named() {
    for mode in [0u8, 2, 6, 7, 8, 15] {
        assert_eq!(unpack(&[], mode, 16), Err(BcpackError::Mode(mode)));
    }
    assert_eq!(BcpackError::Mode(6).to_string(), "BCPack mode 6 is not read yet");
    assert_eq!(BcpackError::History(7).to_string(), "the BCPack data refers to an unknown built-in history entry (7)");
}
