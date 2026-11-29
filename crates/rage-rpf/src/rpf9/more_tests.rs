//! Entries, names, the index format and the container readers of the recovery view, all in memory.

use super::*;

fn entry(offset: u64, stored: u64, size: u64, kind: Kind, head: &[u8]) -> Entry {
    let mut h = [0u8; 16];
    h[..head.len()].copy_from_slice(head);
    Entry { offset, stored, size, streams: 1, kind, head: h, head_len: head.len() as u8 }
}

fn zlib_entry(offset: u64, stored: u64, size: u64) -> Entry {
    entry(offset, stored, size, Kind::Zlib, b"")
}

#[test]
fn a_header_is_read_when_it_has_the_magic_and_enough_bytes() {
    let mut b = vec![0u8; 64];
    b[..4].copy_from_slice(&MAGIC.to_le_bytes());
    b[4..8].copy_from_slice(&0x1000u32.to_le_bytes());
    b[0x24..0x28].copy_from_slice(&77u32.to_le_bytes());
    b[0x2e] = 9;
    assert_eq!(Header::parse(&b), Some(Header { data_offset: 0x1000, entry_count: 77, toc_transform: 9 }));
    assert_eq!(Header::parse(&b[..63]), None);
    b[0] ^= 0xFF;
    assert_eq!(Header::parse(&b), None);
    assert!(Rpf9::is_rpf9(&[0x39, 0x46, 0x50, 0x52, 0]));
    assert!(!Rpf9::is_rpf9(b"RPF7"));
    assert!(!Rpf9::is_rpf9(b"9F"));
}

#[test]
fn the_head_of_an_entry_is_as_long_as_it_says_but_at_most_sixteen_bytes() {
    let mut e = entry(0, 1, 1, Kind::Zlib, b"abcd");
    assert_eq!(e.head(), b"abcd");
    e.head_len = 200;
    assert_eq!(e.head().len(), 16);
    e.head_len = 0;
    assert!(e.head().is_empty());
}

#[test]
fn a_resource_starts_sixteen_bytes_into_a_page_with_zeros_and_a_system_pointer() {
    let mut head = vec![0u8; 8];
    head.extend(0x5000_0040u64.to_le_bytes());
    let res = entry(4096 + 16, 100, 100, Kind::Zlib, &head);
    assert!(res.is_resource());
    assert_eq!(res.extension(), "res");
    for bad in [
        entry(4096, 100, 100, Kind::Zlib, &head),
        entry(4096 + 16, 100, 100, Kind::Awc, &head),
        entry(4096 + 16, 100, 100, Kind::Zlib, &head[..15]),
    ] {
        assert!(!bad.is_resource());
    }
    let mut other_pointer = head.clone();
    other_pointer[8..16].copy_from_slice(&0x5200_0000u64.to_le_bytes());
    assert!(!entry(4096 + 16, 100, 100, Kind::Zlib, &other_pointer).is_resource());
    let mut not_zero = head.clone();
    not_zero[0] = 1;
    assert!(!entry(4096 + 16, 100, 100, Kind::Zlib, &not_zero).is_resource());
}

#[test]
fn an_extension_comes_from_the_kind_then_from_the_first_bytes() {
    assert_eq!(entry(0, 1, 1, Kind::Bink2, b"xx").extension(), "bk2");
    assert_eq!(entry(0, 1, 1, Kind::Awc, b"xx").extension(), "awc");
    assert_eq!(entry(0, 1, 1, Kind::Zlib, b"ADAT1234").extension(), "awc");
    assert_eq!(entry(0, 1, 1, Kind::Native { slot: 3 }, b"KB2j").extension(), "bk2");
    assert_eq!(entry(0, 1, 1, Kind::Zlib, b"<?xml version").extension(), "xml");
    assert_eq!(entry(0, 1, 1, Kind::Zlib, b"<Item>").extension(), "xml");
    assert_eq!(entry(0, 1, 1, Kind::Zlib, b"< item").extension(), "txt");
    assert_eq!(entry(0, 1, 1, Kind::Zlib, b"hello world\n").extension(), "txt");
    assert_eq!(entry(0, 1, 1, Kind::Zlib, b"\xEF\xBB\xBF<a>").extension(), "xml");
    assert_eq!(entry(0, 1, 1, Kind::Zlib, b"PSIN\x01\x02\x03").extension(), "psin");
    assert_eq!(entry(0, 1, 1, Kind::Zlib, b"RBF0\0\0\0\0").extension(), "rbf0");
    assert_eq!(entry(0, 1, 1, Kind::Zlib, b"ZZZZ\x01\x02").extension(), "bin");
    assert_eq!(entry(0, 1, 1, Kind::Zlib, b"").extension(), "bin");
    assert_eq!(entry(0, 1, 1, Kind::Zlib, b"abc\x01def").extension(), "bin");
}

#[test]
fn names_are_cleaned_and_made_unique_by_offset_order() {
    let names = Names::new([
        (0x30, "Car.#dr".to_owned()),
        (0x10, "car.#dr".to_owned()),
        (0x20, "car.#dr".to_owned()),
        (0x40, "..".to_owned()),
        (0x50, "a b/c\u{e4}".to_owned()),
        (0x60, "x".to_owned()),
    ]);
    assert_eq!(names.len(), 5);
    assert!(!names.is_empty());
    assert_eq!(names.get(0x10), Some("car.#dr"));
    assert_eq!(names.get(0x20), Some("car~2.#dr"));
    assert_eq!(names.get(0x30), Some("Car~3.#dr"));
    assert_eq!(names.get(0x40), None);
    assert_eq!(names.get(0x50), Some("a_b_c_"));
    assert_eq!(names.offset_of("CAR~2.#DR"), Some(0x20));
    assert_eq!(names.offset_of("none"), None);
    let all: Vec<(u64, &str)> = names.iter().collect();
    assert_eq!(all.first(), Some(&(0x10, "car.#dr")));
    assert_eq!(all.last(), Some(&(0x60, "x")));
    assert!(Names::new([]).is_empty());
}

#[test]
fn names_are_grouped_by_what_they_start_with() {
    assert_eq!(Names::group("W_pistol.#dr"), "w");
    assert_eq!(Names::group("PROP_barrel_01"), "prop");
    assert_eq!(Names::group("verylongprefixname_x"), "other");
    assert_eq!(Names::group("_x"), "other");
    assert_eq!(Names::group("nounderscore"), "other");
    assert_eq!(Names::group("abcdefghijkl_x"), "abcdefghijkl");
}

#[test]
fn an_entry_follows_the_one_before_on_the_next_sixteen_bytes() {
    let entries = vec![zlib_entry(100, 20, 50), zlib_entry(128, 5, 5), zlib_entry(200, 5, 5)];
    assert!(Rpf9::follows(&entries, 0));
    assert!(!Rpf9::follows(&entries, 1));
    assert!(!Rpf9::follows(&entries, 2), "there is nothing after the last");
    assert!(!Rpf9::follows(&entries, 9));
    let video = vec![zlib_entry(0, 16, 16), entry(16, 16, 16, Kind::Bink2, b"")];
    assert!(!Rpf9::follows(&video, 0), "only zlib parts continue a resource");
}

fn stream(offset: u64, stored: u64, size: u64) -> Stream {
    Stream { offset, stored, size, kind: Kind::Zlib, head: [0; 16], head_len: 0 }
}

#[test]
fn streams_of_a_full_chunk_continue_in_the_next_stream() {
    let joined = join_chunks([stream(64, 100, CHUNK), stream(176, 100, CHUNK), stream(288, 50, 1000)].into_iter());
    assert_eq!(joined.len(), 1);
    assert_eq!((joined[0].offset, joined[0].stored, joined[0].size, joined[0].streams), (64, 274, 2 * CHUNK + 1000, 3));
}

#[test]
fn streams_that_are_not_chunks_of_each_other_are_separate_files() {
    let joined = join_chunks(
        [stream(64, 100, 500), stream(176, 100, 500), stream(400, 10, CHUNK), stream(1000, 10, 10)].into_iter(),
    );
    assert_eq!(joined.iter().map(|e| e.offset).collect::<Vec<_>>(), [64, 176, 400, 1000]);
    let gap = join_chunks([stream(64, 100, CHUNK), stream(192, 10, 10)].into_iter());
    assert_eq!(gap.len(), 2, "a stream not on the next 16-byte boundary does not continue");
}

#[test]
fn a_stream_that_starts_inside_an_earlier_file_is_dropped() {
    let joined = join_chunks([stream(64, 100, 50), stream(100, 10, 10), stream(164, 10, 10)].into_iter());
    assert_eq!(joined.iter().map(|e| e.offset).collect::<Vec<_>>(), [64, 164]);
}

#[test]
fn a_video_is_not_joined_with_a_chunk_before_it() {
    let video = Stream { kind: Kind::Bink2, ..stream(176, 100, CHUNK) };
    let joined = join_chunks([stream(64, 100, CHUNK), video].into_iter());
    assert_eq!(joined.len(), 2);
    assert!(join_chunks(std::iter::empty()).is_empty());
}

fn bink(total_minus_8: u32, frames: u32, width: u32, height: u32) -> Vec<u8> {
    let mut b = vec![0u8; 64];
    b[..4].copy_from_slice(b"KB2j");
    b[4..8].copy_from_slice(&total_minus_8.to_le_bytes());
    b[8..12].copy_from_slice(&frames.to_le_bytes());
    b[20..24].copy_from_slice(&width.to_le_bytes());
    b[24..28].copy_from_slice(&height.to_le_bytes());
    b
}

#[test]
fn a_video_header_must_be_plausible_and_fit_the_file() {
    let ok = bink(52, 100, 1920, 1080);
    let s = bink2_stream(&ok, 0, 1000).unwrap();
    assert_eq!((s.kind, s.stored, s.size, s.head_len), (Kind::Bink2, 60, 60, 16));
    assert!(bink2_stream(&ok, 0, 59).is_none(), "longer than the rest of the file");
    assert!(bink2_stream(&ok, 950, 1000).is_none());
    for bad in [
        bink(52, 0, 1920, 1080),
        bink(52, 10_000_001, 1920, 1080),
        bink(52, 1, 0, 1080),
        bink(52, 1, 16_385, 1080),
        bink(52, 1, 1, 0),
        bink(10, 1, 1, 1),
    ] {
        assert!(bink2_stream(&bad, 0, 1000).is_none());
    }
}

fn awc_with(flags: u16, count: u32, header: u32, stream_word: u32, chunks: &[u64]) -> Vec<u8> {
    let mut out = b"ADAT".to_vec();
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&header.to_le_bytes());
    out.extend_from_slice(&stream_word.to_le_bytes());
    for c in chunks {
        out.extend_from_slice(&c.to_le_bytes());
    }
    out.resize(out.len().max(header as usize), 0);
    out
}

#[test]
fn the_length_of_an_audio_container_is_where_its_last_chunk_ends() {
    let chunk = |size: u64, offset: u64| (size << 28) | offset;
    let data = awc_with(0, 1, 40, 1 << 29, &[chunk(100, 40)]);
    assert_eq!(awc_len(&data), Some(140));
    let two = awc_with(0, 1, 48, 2 << 29, &[chunk(10, 100), chunk(20, 200)]);
    assert_eq!(awc_len(&two), Some(220));
    let none = awc_with(0, 1, 20, 0, &[]);
    assert_eq!(awc_len(&none), Some(20), "without chunks it ends with its header");
}

#[test]
fn damaged_audio_containers_have_no_length() {
    let chunk = (100u64 << 28) | 40;
    let good = awc_with(0, 1, 40, 1 << 29, &[chunk]);
    assert!(awc_len(&good).is_some());
    let mut wrong_version = good.clone();
    wrong_version[4] = 2;
    assert_eq!(awc_len(&wrong_version), None);
    let mut wrong_magic = good.clone();
    wrong_magic[0] = b'X';
    assert_eq!(awc_len(&wrong_magic), None);
    assert_eq!(awc_len(&good[..15]), None);
    assert_eq!(awc_len(&awc_with(0, 0, 40, 0, &[])), None, "no streams");
    assert_eq!(awc_len(&awc_with(0, 70_000, 40, 0, &[])), None, "too many streams");
    assert_eq!(awc_len(&awc_with(0, 1, 24, 1 << 29, &[chunk])), None, "the table reaches past the header");
    assert_eq!(awc_len(&awc_with(0, 1, 40, 5 << 29, &[chunk])), None, "the table is cut off");
}

#[test]
fn the_chunk_end_adds_offset_and_size() {
    assert_eq!(awc_chunk_end((7 << 28) | 3), 10);
    assert_eq!(awc_chunk_end(0xF000_0000_0000_0000 | (1 << 28) | 0x0FFF_FFFF), 0x0FFF_FFFF + 1);
}

fn indexed() -> Vec<Entry> {
    let mut video = entry(2000, 500, 500, Kind::Bink2, b"KB2j");
    video.streams = 1;
    let mut chunks = zlib_entry(100, 900, 70_000);
    chunks.streams = 3;
    chunks.head_len = 4;
    chunks.head[..4].copy_from_slice(b"abcd");
    vec![chunks, video, entry(3000, 64, 64, Kind::Awc, b"ADAT")]
}

#[test]
fn an_index_survives_encoding_and_decoding() {
    let entries = indexed();
    let bytes = encode_index(&entries);
    assert_eq!(bytes.len(), 3 * INDEX_RECORD);
    assert_eq!(decode_index(&bytes), Some(entries));
    assert_eq!(decode_index(&[]), Some(Vec::new()));
}

#[test]
fn native_entries_are_not_stored_in_an_index() {
    let native = entry(100, 10, 10, Kind::Native { slot: 4 }, b"");
    let bytes = encode_index(&[native]);
    assert_eq!(bytes[28], u8::MAX);
    assert_eq!(decode_index(&bytes), None);
}

#[test]
fn an_index_with_a_partial_record_is_refused() {
    let bytes = encode_index(&indexed());
    assert_eq!(decode_index(&bytes[..bytes.len() - 1]), None);
    assert_eq!(decode_index(&bytes[..1]), None);
}

#[test]
fn an_index_must_be_sorted_without_overlap() {
    let overlapping = encode_index(&[zlib_entry(100, 200, 200), zlib_entry(250, 10, 10)]);
    assert_eq!(decode_index(&overlapping), None);
    let unsorted = encode_index(&[zlib_entry(500, 10, 10), zlib_entry(100, 10, 10)]);
    assert_eq!(decode_index(&unsorted), None);
    let touching = encode_index(&[zlib_entry(100, 100, 100), zlib_entry(200, 10, 10)]);
    assert_eq!(decode_index(&touching).map(|e| e.len()), Some(2));
}

#[test]
fn implausible_records_are_refused() {
    let one = |e: Entry| decode_index(&encode_index(&[e]));
    assert!(one(zlib_entry(64, 10, 10)).is_some());
    assert!(one(zlib_entry(63, 10, 10)).is_none(), "inside the header");
    assert!(one(zlib_entry(100, 0, 10)).is_none(), "nothing stored");
    assert!(one(zlib_entry(100, 10, 0)).is_none(), "nothing in it");
    assert!(one(zlib_entry(u64::MAX - 5, 10, 10)).is_none(), "overflows the file");
    let mut no_streams = zlib_entry(100, 10, 10);
    no_streams.streams = 0;
    assert!(one(no_streams).is_none());
    let mut too_many = zlib_entry(100, 10, 10);
    too_many.streams = 11;
    assert!(one(too_many).is_none());
    let mut long_head = zlib_entry(100, 10, 3);
    long_head.head_len = 4;
    assert!(one(long_head).is_none(), "a head longer than the file");
    let mut chained_video = entry(100, 10, 10, Kind::Bink2, b"");
    chained_video.streams = 2;
    assert!(one(chained_video).is_none(), "only zlib files have several streams");
    assert!(one(entry(100, 10, 12, Kind::Awc, b"")).is_none(), "a stored file is as large as it is stored");
}

#[test]
fn an_unknown_kind_byte_is_refused() {
    let mut bytes = encode_index(&[zlib_entry(100, 10, 10)]);
    bytes[28] = 3;
    assert_eq!(decode_index(&bytes), None);
}

#[test]
fn a_stored_entry_is_copied_when_its_sizes_agree() {
    let e = entry(0, 5, 5, Kind::Awc, b"");
    let mut out = Vec::new();
    assert_eq!(copy_plain(&e, &mut &b"hello"[..], &mut out, || RpfError::Cancelled).unwrap(), 5);
    assert_eq!(out, b"hello");
}

#[test]
fn a_stored_entry_with_other_sizes_or_more_streams_is_refused() {
    let outside = || RpfError::Cancelled;
    let mut out = Vec::new();
    let short = entry(0, 5, 5, Kind::Awc, b"");
    assert!(copy_plain(&short, &mut &b"hell"[..], &mut out, outside).is_err());
    assert!(copy_plain(&entry(0, 5, 6, Kind::Awc, b""), &mut &b"hello"[..], &mut out, outside).is_err());
    let mut two = entry(0, 5, 5, Kind::Awc, b"");
    two.streams = 2;
    assert!(copy_plain(&two, &mut &b"hello"[..], &mut Vec::new(), outside).is_err());
}

#[test]
fn the_extension_of_a_head_comes_from_a_magic_or_the_kind_of_text() {
    assert_eq!(extension_of(b"ADAT"), Some("awc".to_owned()));
    assert_eq!(extension_of(b"KB2i"), Some("bk2".to_owned()));
    assert_eq!(extension_of(b"0DRP\x01"), Some("0drp".to_owned()));
    assert_eq!(extension_of(b"SPS1\0"), Some("sps1".to_owned()));
    assert_eq!(extension_of(b"\x00\x01"), None);
    assert_eq!(extension_of(b""), None);
    assert_eq!(extension_of(b"\xEF\xBB\xBF"), None);
}
