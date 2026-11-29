use super::super::BcpackError;
use super::super::lanes::decode_lanes;
use super::encoder::{interleave, payload, piece, pieces, quality_for};

fn damaged(msg: &str) -> BcpackError {
    BcpackError::Damaged(msg.into())
}

/// A deterministic run of symbols of `width` bits.
fn run(n: usize, width: usize) -> Vec<u32> {
    let mut state = 12345u32;
    (0..n)
        .map(|_| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (state >> 16) % (1 << width)
        })
        .collect()
}

fn single_lane(symbols: &[u32], width: usize) -> Vec<u8> {
    let q = quality_for(symbols, width);
    piece(&payload(symbols, width, q).unwrap(), q, 0)
}

#[test]
fn a_lane_decodes_to_the_symbols_it_was_coded_from() {
    let symbols = [3, 0, 7, 1, 1, 15, 2];
    let raw = single_lane(&symbols, 4);
    assert_eq!(decode_lanes(&raw, &[4], symbols.len()).unwrap(), [symbols.to_vec()]);
}

#[test]
fn a_single_symbol_takes_four_bytes_of_state_and_two_of_header() {
    let q = quality_for(&[1], 4);
    let p = payload(&[1], 4, q).unwrap();
    assert_eq!(p.len(), 4);
    assert_eq!(decode_lanes(&piece(&p, q, 0), &[4], 1).unwrap(), [vec![1]]);
}

#[test]
fn a_lane_with_no_symbols_reads_nothing() {
    assert_eq!(decode_lanes(&[], &[4, 5], 0).unwrap(), [Vec::<u32>::new(), Vec::new()]);
    assert_eq!(decode_lanes(&[0, 0, 0], &[4], 0).unwrap(), [Vec::<u32>::new()]);
    assert_eq!(decode_lanes(&[1], &[4], 0).unwrap_err(), damaged("data is left over after the last lane"));
}

#[test]
fn a_long_piece_has_a_three_byte_header() {
    let symbols = run(600, 8);
    let q = quality_for(&symbols, 8);
    let p = payload(&symbols, 8, q).unwrap();
    assert!(p.len() > 257, "{}", p.len());
    let raw = piece(&p, q, 0);
    assert_eq!(raw[0] & 0x20, 0x20);
    assert_eq!(decode_lanes(&raw, &[8], symbols.len()).unwrap(), [symbols]);
}

#[test]
fn a_lane_may_come_in_several_pieces() {
    let symbols = run(300, 8);
    let q = quality_for(&symbols, 8);
    let p = payload(&symbols, 8, q).unwrap();
    for cuts in [vec![10], vec![4, 5], vec![50, 120, 200]] {
        let raw = pieces(&p, &cuts, q);
        assert_eq!(decode_lanes(&raw, &[8], symbols.len()).unwrap(), vec![symbols.clone()], "cuts {cuts:?}");
    }
}

#[test]
fn the_header_can_narrow_the_symbols_of_a_lane() {
    let symbols = [1, 0, 2, 3, 1];
    let q = quality_for(&symbols, 2);
    let raw = piece(&payload(&symbols, 2, q).unwrap(), q, 2);
    assert_eq!(decode_lanes(&raw, &[4], symbols.len()).unwrap(), [symbols.to_vec()]);
}

#[test]
fn trailing_zero_bytes_are_padding() {
    let symbols = [2, 2, 5];
    let mut raw = single_lane(&symbols, 3);
    raw.extend_from_slice(&[0, 0, 0, 0]);
    assert_eq!(decode_lanes(&raw, &[3], 3).unwrap(), [symbols.to_vec()]);
    raw.push(1);
    assert_eq!(decode_lanes(&raw, &[3], 3).unwrap_err(), damaged("data is left over after the last lane"));
}

#[test]
fn lanes_take_their_bytes_in_turn() {
    let symbols = run(40, 4);
    let stream = single_lane(&symbols, 4);
    for lanes in [2usize, 5, 8] {
        let raw = interleave(&vec![stream.clone(); lanes]);
        let got = decode_lanes(&raw, &vec![4; lanes], symbols.len()).unwrap();
        assert_eq!(got, vec![symbols.clone(); lanes], "{lanes} lanes");
    }
}

/// A symbol and a quality that code it in just the four bytes of state: no byte is fed in while decoding.
fn cheap(width: usize, nth: usize) -> (u32, usize) {
    (0..1u32 << width)
        .flat_map(|s| (0..16).map(move |q| (s, q)))
        .filter(|&(s, q)| payload(&[s], width, q).is_some_and(|p| p.len() == 4))
        .nth(nth)
        .expect("a cheap symbol")
}

fn cheap_stream(width: usize, nth: usize) -> (u32, Vec<u8>) {
    let (s, q) = cheap(width, nth);
    (s, piece(&payload(&[s], width, q).unwrap(), q, 0))
}

#[test]
fn lanes_with_different_symbols_and_widths_share_one_stream() {
    let lanes = [(4usize, 3usize), (6, 0), (8, 5)];
    let made: Vec<(u32, Vec<u8>)> = lanes.iter().map(|&(w, n)| cheap_stream(w, n)).collect();
    let streams: Vec<Vec<u8>> = made.iter().map(|m| m.1.clone()).collect();
    let widths: Vec<u8> = lanes.iter().map(|l| l.0 as u8).collect();
    let got = decode_lanes(&interleave(&streams), &widths, 1).unwrap();
    assert_eq!(got, made.iter().map(|m| vec![m.0]).collect::<Vec<_>>());
}

#[test]
fn more_lanes_than_the_byte_budget_wait_for_their_turn() {
    let made: Vec<(u32, Vec<u8>)> = (0..12).map(|i| cheap_stream(4 + i % 3, i)).collect();
    let streams: Vec<Vec<u8>> = made.iter().map(|m| m.1.clone()).collect();
    let widths: Vec<u8> = (0..12).map(|i| 4 + (i % 3) as u8).collect();
    let got = decode_lanes(&interleave(&streams), &widths, 1).unwrap();
    assert_eq!(got, made.iter().map(|m| vec![m.0]).collect::<Vec<_>>());
}

#[test]
fn data_that_ends_too_early_is_damaged() {
    assert_eq!(decode_lanes(&[], &[4], 1).unwrap_err(), damaged("the data ends too early"));
    let raw = single_lane(&[1, 2, 3], 4);
    assert_eq!(decode_lanes(&raw[..raw.len() - 1], &[4], 3).unwrap_err(), damaged("the data ends too early"));
}

#[test]
fn a_symbol_width_outside_one_to_ten_is_damaged() {
    // The header takes up to three off the lane's width.
    assert_eq!(decode_lanes(&[3 << 6, 3, 0, 0, 0, 0], &[3], 1).unwrap_err(), damaged("a symbol width out of range"));
    assert_eq!(decode_lanes(&[3 << 6, 3, 0, 0, 0, 0], &[2], 1).unwrap_err(), damaged("a symbol width out of range"));
}

#[test]
fn bytes_the_piece_does_not_use_are_damage() {
    let q = quality_for(&[1], 4);
    let mut p = payload(&[1], 4, q).unwrap();
    p.push(0x55);
    assert_eq!(
        decode_lanes(&piece(&p, q, 0), &[4], 1).unwrap_err(),
        damaged("a piece of a lane does not end at its home state")
    );
}

#[test]
fn a_flushed_piece_may_leave_out_the_zero_bytes_at_the_end() {
    let (symbols, q, p) = (3..3000)
        .find_map(|n| {
            let symbols = run(n, 4);
            let q = quality_for(&symbols, 4);
            let p = payload(&symbols, 4, q)?;
            (p.len() > 5 && *p.last().unwrap() == 0).then_some((symbols, q, p))
        })
        .expect("a stream whose last byte is zero");
    let mut raw = piece(&p[..p.len() - 1], q, 0);
    raw[0] |= 1 << 4;
    assert_eq!(decode_lanes(&raw, &[4], symbols.len()).unwrap(), vec![symbols.clone()]);
    let mut whole = piece(&p, q, 0);
    whole[0] |= 1 << 4;
    assert_eq!(decode_lanes(&whole, &[4], symbols.len()).unwrap(), [symbols]);
}

#[test]
fn a_flushed_piece_that_runs_out_of_bytes_early_is_damaged() {
    let symbols = run(50, 4);
    let q = quality_for(&symbols, 4);
    let p = payload(&symbols, 4, q).unwrap();
    let mut raw = piece(&p[..p.len() / 2], q, 0);
    raw[0] |= 1 << 4;
    assert!(decode_lanes(&raw, &[4], symbols.len()).is_err());
}

#[test]
fn a_lane_that_reaches_its_home_state_before_its_last_symbol_is_damaged() {
    let (_, raw) = cheap_stream(4, 0);
    assert_eq!(decode_lanes(&raw, &[4], 2).unwrap_err(), damaged("a lane ends before its last symbol"));
    let (_, other) = cheap_stream(4, 1);
    let raw = interleave(&[other, raw]);
    assert_eq!(decode_lanes(&raw, &[4, 4], 2).unwrap_err(), damaged("a lane ends before its last symbol"));
}
