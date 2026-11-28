//! The header and encryption helpers of native archives that need no cipher.

use super::*;

fn set16(h: &mut [u8], at: usize, v: u16) {
    h[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

fn set32(h: &mut [u8], at: usize, v: u32) {
    h[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn header(selector: u8) -> Vec<u8> {
    let mut h = vec![0u8; 256];
    h[..4].copy_from_slice(b"9FPR");
    h[0x2e] = selector;
    h
}

#[test]
fn the_selector_needs_the_magic_and_a_full_fixed_part() {
    assert_eq!(header_selector(&header(9)), Some(9));
    assert_eq!(header_selector(&header(0)), Some(0));
    assert_eq!(header_selector(&header(9)[..63]), None);
    let mut wrong = header(9);
    wrong[0] = b'X';
    assert_eq!(header_selector(&wrong), None);
    assert_eq!(header_selector(&[]), None);
}

#[test]
fn the_directory_is_rounded_up_to_sixteen_bytes() {
    let mut h = header(9);
    for (count, blob) in [(0u16, 64usize), (1, 80), (2, 80), (3, 96), (4, 96), (5, 112)] {
        set16(&mut h, 0x1a, count);
        assert_eq!(directory_end(&h), Some((usize::from(count), blob)), "{count}");
    }
    assert_eq!(directory_end(&h[..0x1b]), None);
}

#[test]
fn a_layout_has_its_blob_spans_and_split() {
    let mut h = header(9);
    set16(&mut h, 0x1a, 4);
    set32(&mut h, 0x1c, 64);
    set32(&mut h, 0x30, 16);
    set32(&mut h, 8, 192);
    let l = header_layout(&h).unwrap();
    assert_eq!((l.count, l.blob, l.prefix, l.split), (4, 96, 144, 192));
}

#[test]
fn layouts_with_spans_in_the_wrong_order_or_outside_are_rejected() {
    let make = |tail: u32, split: u32| {
        let mut h = header(9);
        set16(&mut h, 0x1a, 4);
        set32(&mut h, 0x1c, 64);
        set32(&mut h, 0x30, tail);
        set32(&mut h, 8, split);
        h
    };
    assert!(header_layout(&make(16, 192)).is_some());
    assert!(header_layout(&make(1000, 192)).is_none(), "the tail is longer than the metadata");
    assert!(header_layout(&make(100, 192)).is_none(), "the prefix would start before the blob");
    assert!(header_layout(&make(16, 150)).is_none(), "the split lies inside the metadata");
    assert!(header_layout(&make(16, 257)).is_none(), "the split lies outside the header");
    assert!(header_layout(&header(9)[..0x20]).is_none());
}

fn layout(count: usize, blob: usize) -> HeaderLayout {
    HeaderLayout { count, blob, prefix: 0, split: 0 }
}

#[test]
fn the_descriptor_of_type_one_is_found_by_its_offset() {
    let mut h = header(9);
    set16(&mut h, 64, 5);
    set16(&mut h, 72, 1);
    set32(&mut h, 76, 24);
    assert_eq!(find_descriptor(&h, &layout(2, 96)), Some(120));
    assert_eq!(find_descriptor(&h, &layout(1, 96)), None);
    assert_eq!(find_descriptor(&h, &layout(0, 96)), None);
    set32(&mut h, 76, u32::MAX);
    assert_eq!(find_descriptor(&h, &layout(2, usize::MAX)), None);
}

#[test]
fn a_descriptor_gives_a_key_and_an_initial_counter() {
    let mut h = header(9);
    set32(&mut h, 100, 0x10000007);
    set16(&mut h, 104, 16);
    for i in 0..16 {
        h[106 + i] = i as u8 + 1;
    }
    let (key, iv) = descriptor_key(&h, 100).unwrap();
    assert_eq!(key, 0x10000007);
    assert_eq!(iv.to_vec(), (1..=16).collect::<Vec<u8>>());
    set16(&mut h, 104, 17);
    assert!(descriptor_key(&h, 100).is_none(), "only 16-byte counters are known");
    assert!(descriptor_key(&h, 250).is_none());
}

fn record(algorithm: u16, head: u32, run: u32, gap: u32, tail: u32) -> [u8; 64] {
    let mut r = [0u8; 64];
    r[0..4].copy_from_slice(&0xABu32.to_le_bytes());
    r[4..6].copy_from_slice(&algorithm.to_le_bytes());
    for (i, b) in r[6..22].iter_mut().enumerate() {
        *b = i as u8;
    }
    for (at, v) in [(24, head), (32, run), (40, gap), (48, tail)] {
        r[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    r
}

#[test]
fn an_encryption_record_gives_key_counter_and_pattern() {
    let e = Encryption::parse(&record(17, 0x20, 0x40, 0x60, 0x10), 0x1000).unwrap();
    assert_eq!((e.key, e.head, e.run, e.gap, e.tail_start), (0xAB, 0x20, 0x40, 0x60, 0xFF0));
    assert_eq!(e.iv.to_vec(), (0..16).collect::<Vec<u8>>());
}

#[test]
fn encryption_records_with_odd_values_or_algorithms_are_refused() {
    for (record, why) in [
        (record(16, 0, 0, 0, 0), "unsupported encryption algorithm"),
        (record(17, 1, 0, 0, 0), "unaligned encryption pattern"),
        (record(17, 0, 8, 0, 0), "unaligned encryption pattern"),
        (record(17, 0, 0, 24, 0), "unaligned encryption pattern"),
        (record(17, 0, 0, 0, 4), "unaligned encryption pattern"),
    ] {
        assert_eq!(Encryption::parse(&record, 100).err().unwrap(), why);
    }
    assert_eq!(Encryption::parse(&record(17, 0, 0, 0, 0)[..40], 100).err().unwrap(), "short encryption record");
    assert_eq!(Encryption::parse(&[], 100).err().unwrap(), "unsupported encryption algorithm");
}

#[test]
fn a_tail_longer_than_the_member_covers_all_of_it() {
    let e = Encryption::parse(&record(17, 0, 0, 0, 0x2000), 0x100).unwrap();
    assert_eq!(e.tail_start, 0);
    assert_eq!(e.span(0), (true, u64::MAX));
}

#[test]
fn a_pattern_without_runs_and_gaps_leaves_the_middle_clear() {
    let e = Encryption::parse(&record(17, 0x10, 0, 0, 0x10), 0x100).unwrap();
    assert_eq!(e.span(0), (true, 0x10));
    assert_eq!(e.span(0x10), (false, 0xF0));
    assert_eq!(e.span(0xF0), (true, u64::MAX));
}

#[test]
fn a_run_ends_where_the_next_gap_or_the_tail_begins() {
    let e = Encryption::parse(&record(17, 0, 0x20, 0x20, 0x20), 0x100).unwrap();
    assert_eq!(e.span(0x00), (true, 0x20));
    assert_eq!(e.span(0x10), (true, 0x20));
    assert_eq!(e.span(0x20), (false, 0x40));
    assert_eq!(e.span(0xC0), (true, 0xE0));
    assert_eq!(e.span(0xE0), (true, u64::MAX));
}

#[test]
fn the_words_of_a_record_are_read_with_bounds_checks() {
    assert_eq!(u16_at(&[1, 2, 3], 1), Some(0x0302));
    assert_eq!(u16_at(&[1, 2, 3], 2), None);
    assert_eq!(u32_at(&[1, 2, 3, 4], 0), Some(0x0403_0201));
    assert_eq!(u32_at(&[1, 2, 3, 4], 1), None);
    assert_eq!(u32_at(&[1, 2, 3, 4], usize::MAX), None);
}
