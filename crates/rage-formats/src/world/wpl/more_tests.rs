use super::*;

fn header(counts: &[(usize, u32)]) -> Vec<u8> {
    let mut d = vec![0u8; HEADER];
    d[0] = 3;
    for (slot, count) in counts {
        d[slot * 4..slot * 4 + 4].copy_from_slice(&count.to_le_bytes());
    }
    d
}

fn message<T>(r: Result<T, WplError>) -> String {
    match r {
        Ok(_) => panic!("expected an error"),
        Err(e) => e.to_string(),
    }
}

fn hash(n: &str) -> u32 {
    rage_core::hash::joaat(n)
}

fn fields(line: &str) -> Vec<String> {
    split_fields(line).unwrap()
}

#[test]
fn only_files_with_version_three_and_a_full_header_are_placement_files() {
    assert!(is_wpl(&header(&[])));
    assert!(!is_wpl(&header(&[])[..HEADER - 1]));
    let mut d = header(&[]);
    d[0] = 4;
    assert!(!is_wpl(&d));
    assert_eq!(message(parse(&d)), "not a GTA IV placement file (version 3)");
}

#[test]
fn a_count_in_an_unused_slot_is_an_error() {
    assert_eq!(message(parse(&header(&[(2, 1)]))), "unknown section 2 with 1 records");
    assert_eq!(message(parse(&header(&[(15, 9)]))), "unknown section 15 with 9 records");
}

#[test]
fn records_running_past_the_end_name_their_section() {
    let mut d = header(&[(1, 2)]);
    d.extend(vec![0u8; 48]);
    assert_eq!(message(parse(&d)), "inst: 2 records run past the end");
    assert_eq!(message(parse(&header(&[(4, u32::MAX)]))), "cars: 4294967295 records run past the end");
}

#[test]
fn every_section_is_read_in_order_and_written_back_identically() {
    let slots = [(1, 1), (3, 1), (4, 1), (5, 1), (9, 1), (10, 1), (11, 1), (16, 1)];
    let mut d = header(&slots.map(|(s, c)| (s, c)));
    for (n, (_, _, size)) in SECTIONS.iter().enumerate() {
        d.extend(vec![n as u8 + 1; *size]);
    }
    d.extend_from_slice(b"pad");
    let wpl = parse(&d).unwrap();
    assert_eq!(wpl.version, 3);
    assert_eq!(wpl.instances.len(), 1);
    assert_eq!(wpl.instances[0].extra, [0x0101_0101; 2]);
    let names: Vec<&str> = wpl.other.iter().map(|(n, _)| *n).collect();
    assert_eq!(names, ["grge", "cars", "cull", "strbig", "lcul", "zone", "blok"]);
    assert_eq!(wpl.other[1].1, vec![vec![3u8; 56]]);
    assert_eq!(wpl.trailing, b"pad");
    assert_eq!(record_count(&wpl), 8);
    assert_eq!(write(&wpl), d);
}

#[test]
fn write_leaves_out_sections_it_does_not_know() {
    let wpl = Wpl { version: 3, instances: vec![], other: vec![("bogus", vec![vec![1; 4]])], trailing: vec![] };
    assert_eq!(write(&wpl), header(&[]));
}

#[test]
fn quoting_escapes_quotes_backslashes_and_control_bytes() {
    assert_eq!(quote(b"a\"b\\c\x01\xFF d"), "\"a\\\"b\\\\c\\x01\\xFF d\"");
    assert_eq!(unquote(&quote(b"a\"b\\c\x01\xFF d")), Some(Ok(b"a\"b\\c\x01\xFF d".to_vec())));
}

#[test]
fn unquote_reports_bad_escapes_and_ignores_unquoted_fields() {
    assert_eq!(unquote("plain"), None);
    assert_eq!(unquote("\"open"), None);
    assert_eq!(unquote("\"\\q\""), Some(Err("bad escape in \"\\q\"".into())));
    assert_eq!(unquote("\"\\x4\""), Some(Err("bad escape in \"\\x4\"".into())));
    assert_eq!(unquote("\"\\xZZ\""), Some(Err("bad escape in \"\\xZZ\"".into())));
    assert_eq!(unquote("\"tail\\\""), Some(Err("bad escape in \"tail\\\"".into())));
}

#[test]
fn numbers_are_written_as_floats_with_a_point_or_exponent() {
    assert_eq!(num(5.0), "5.0");
    assert_eq!(num(-0.5), "-0.5");
    assert_eq!(num(1e-7), "1e-7");
    assert_eq!(num(f32::INFINITY), "inf");
}

#[test]
fn generic_fields_tell_text_floats_and_integers_apart() {
    let mut rec = b"hello\0\0\0".to_vec();
    rec.extend(1.5f32.to_le_bytes());
    rec.extend(7u32.to_le_bytes());
    rec.extend(0u32.to_le_bytes());
    rec.extend(0x8000_0000u32.to_le_bytes());
    rec.extend(b"abcd\0\0\0\0");
    assert_eq!(generic_fields(&rec), ["\"hello\"", "1.5", "7", "0.0", "-0.0", "1684234849", "0.0"]);
}

#[test]
fn words_are_floats_hex_or_integers() {
    assert_eq!(parse_word("1.5"), Ok(1.5f32.to_bits()));
    assert_eq!(parse_word("1e3"), Ok(1000.0f32.to_bits()));
    assert_eq!(parse_word("-inf"), Ok(f32::NEG_INFINITY.to_bits()));
    assert_eq!(parse_word("0x1e"), Ok(30));
    assert_eq!(parse_word("0XFF"), Ok(255));
    assert_eq!(parse_word("-1"), Ok(u32::MAX));
    assert_eq!(parse_word("4294967295"), Ok(u32::MAX));
    assert_eq!(parse_word("4294967296"), Err("\"4294967296\" is not a number".into()));
    assert_eq!(parse_word("-2147483649"), Err("\"-2147483649\" is not a number".into()));
    assert_eq!(parse_word("0xZZ"), Err("\"0xZZ\" is not a hex number".into()));
    assert_eq!(parse_word("abc"), Err("\"abc\" is not a number".into()));
    assert!(parse_word("1.5.5").is_err());
}

#[test]
fn fields_are_split_at_commas_outside_quotes() {
    assert_eq!(fields("a, \"b, c\" ,d"), ["a", "\"b, c\"", "d"]);
    assert_eq!(fields("\"x\\\",y\", 2"), ["\"x\\\",y\"", "2"]);
    assert_eq!(fields(""), [""]);
    assert_eq!(split_fields("\"open, 1"), Err("a quote is not closed".into()));
}

#[test]
fn a_generic_record_pads_text_and_fills_up_to_its_size() {
    let rec = generic_record(&fields("\"abcde\", 1.5, -1"), 16).unwrap();
    let mut expected = b"abcde\0\0\0".to_vec();
    expected.extend(1.5f32.to_le_bytes());
    expected.extend(u32::MAX.to_le_bytes());
    assert_eq!(rec, expected);
    assert_eq!(generic_record(&fields("1"), 8).unwrap(), [1, 0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn a_generic_record_that_is_too_long_is_refused() {
    assert_eq!(
        generic_record(&fields("1, 2, 3"), 8),
        Err("12 bytes of fields, but records of this section have 8".into())
    );
    assert_eq!(generic_record(&fields("\"a\\q\""), 8), Err("bad escape in \"a\\q\"".into()));
}

#[test]
fn a_blok_record_round_trips_through_its_fields() {
    let mut rec = vec![0u8; 132];
    rec[0] = 2;
    rec[4..9].copy_from_slice(b"maker");
    rec[96] = 9;
    rec[108..112].copy_from_slice(&(-3.5f32).to_le_bytes());
    let f = blok_fields(&rec);
    assert_eq!(f.len(), 11);
    assert_eq!(f[..3], ["2", "\"maker\"", "9"]);
    assert_eq!(f[5], "-3.5");
    assert_eq!(blok_record(&f).unwrap(), rec);
}

#[test]
fn a_blok_record_with_wrong_fields_is_refused() {
    assert_eq!(blok_record(&fields("1, 2")), Err("a blok line has 11 fields, not 2".into()));
    let mut f = fields("1, x, 0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0");
    assert_eq!(blok_record(&f), Err("the second field of a blok line is quoted text".into()));
    f[1] = format!("\"{}\"", "a".repeat(92));
    assert_eq!(blok_record(&f), Err("the blok text is longer than 91 characters".into()));
    f[1] = format!("\"{}\"", "a".repeat(91));
    assert!(blok_record(&f).is_ok());
    f[1] = "\"ok\"".into();
    f[5] = "north".into();
    assert_eq!(blok_record(&f), Err("\"north\" is not a number".into()));
}

#[test]
fn a_model_is_a_hash_or_a_name() {
    assert_eq!(model_hash("0x1F", &hash), Ok(0x1F));
    assert_eq!(model_hash("0Xff", &hash), Ok(0xFF));
    assert_eq!(model_hash("lamp", &hash), Ok(hash("lamp")));
    assert_eq!(model_hash("0xQ", &hash), Err("\"0xQ\" is not a hash".into()));
    assert_eq!(model_hash("", &hash), Err("the model name is empty".into()));
}

#[test]
fn an_inst_line_needs_twelve_fields() {
    assert_eq!(instance_from_fields(&fields("1.0, 2.0"), &hash).unwrap_err(), "an inst line has 12 fields, not 2");
    let i = instance_from_fields(&fields("1.0, 2.0, 3.0, 0.0, 0.0, 0.0, 1.0, lamp, 4, -1, 5, 0x10"), &hash).unwrap();
    assert_eq!(
        i,
        Instance {
            position: [1.0, 2.0, 3.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
            model_hash: hash("lamp"),
            flags: 4,
            lod: -1,
            extra: [5, 16],
        }
    );
    let bad = fields("1.0, 2.0, x, 0.0, 0.0, 0.0, 1.0, lamp, 4, -1, 5, 0");
    assert_eq!(instance_from_fields(&bad, &hash).unwrap_err(), "\"x\" is not a number");
}

#[test]
fn from_text_ignores_comments_blank_lines_and_the_case_of_keywords() {
    let text = "# comment\n\nINST\n 1.0, 2.0, 3.0, 0.0, 0.0, 0.0, 1.0, 0x5, 0, -1, 0, 0 \nEnd\n";
    let wpl = from_text(text, hash, None).unwrap();
    assert_eq!(wpl.version, 3);
    assert_eq!(wpl.instances.len(), 1);
    assert_eq!(wpl.instances[0].model_hash, 5);
    assert!(wpl.other.is_empty());
}

#[test]
fn the_version_line_is_read_and_checked() {
    let wpl = from_text("# GTA IV placement file, version 7\n", hash, None).unwrap();
    assert_eq!(wpl.version, 7);
    assert_eq!(
        message(from_text("\n# GTA IV placement file, version x\n", hash, None)),
        "line 2: \"x\" is not a version number"
    );
}

#[test]
fn from_text_takes_version_and_trailing_bytes_from_the_original() {
    let original = Wpl { version: 3, instances: vec![], other: vec![], trailing: vec![9, 9] };
    let wpl = from_text("", hash, Some(&original)).unwrap();
    assert_eq!(wpl.trailing, [9, 9]);
    assert!(from_text("", hash, None).unwrap().trailing.is_empty());
}

#[test]
fn from_text_errors_name_the_line() {
    assert_eq!(
        message(from_text("# a\nroads\nend", hash, None)),
        "line 2: \"roads\" is not a section (inst, cars, zone, …)"
    );
    assert_eq!(message(from_text("zone\nend\nzone\nend", hash, None)), "line 3: section zone appears twice");
    let one = "inst\n1.0, 2.0, 3.0, 0.0, 0.0, 0.0, 1.0, 0x5, 0, -1, 0, 0\nend\n";
    assert_eq!(message(from_text(&format!("{one}inst\nend"), hash, None)), "line 4: section inst appears twice");
    assert_eq!(message(from_text("zone\n1, \"x\nend", hash, None)), "line 2: a quote is not closed");
    assert_eq!(message(from_text("inst\n1.0, 2.0\nend", hash, None)), "line 2: an inst line has 12 fields, not 2");
    assert_eq!(message(from_text("cars\n1, 2, zz\nend", hash, None)), "line 2: \"zz\" is not a number");
    assert_eq!(
        message(from_text("zone\n1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0\nend", hash, None)),
        "line 2: 28 bytes of fields, but records of this section have 24"
    );
}

#[test]
fn a_section_without_end_is_an_error() {
    assert_eq!(message(from_text("zone\n1, 2", hash, None)), "section zone has no end");
    assert_eq!(message(from_text("inst", hash, None)), "section inst has no end");
}

#[test]
fn sections_are_put_in_file_order() {
    let wpl = from_text("zone\n1, 2\nend\ncars\n3\nend\n", hash, None).unwrap();
    let names: Vec<&str> = wpl.other.iter().map(|(n, _)| *n).collect();
    assert_eq!(names, ["cars", "zone"]);
    assert_eq!(wpl.other[0].1[0].len(), 56);
    assert_eq!(wpl.other[1].1[0][..8], [1, 0, 0, 0, 2, 0, 0, 0]);
}

#[test]
fn identical_lines_reuse_the_original_records_in_order() {
    let mut a = vec![0u8; 24];
    a[..8].copy_from_slice(b"hello\0AA");
    let mut b = a.clone();
    b[6..8].copy_from_slice(b"BB");
    let original =
        Wpl { version: 3, instances: vec![], other: vec![("zone", vec![a.clone(), b.clone()])], trailing: vec![] };
    let text = to_text(&original, |_| None);
    let wpl = from_text(&text, hash, Some(&original)).unwrap();
    assert_eq!(wpl.other, vec![("zone", vec![a, b])]);
    let without = from_text(&text, hash, None).unwrap();
    assert_eq!(without.other[0].1[0][..8], *b"hello\0\0\0");
}

#[test]
fn to_text_writes_the_header_instances_and_hashes_for_unknown_models() {
    let wpl = Wpl {
        version: 3,
        instances: vec![Instance {
            position: [0.0, 1.0, -2.5],
            rotation: [0.0, 0.0, 0.0, 1.0],
            model_hash: 0x1A2B,
            flags: 3,
            lod: -1,
            extra: [4, 5],
        }],
        other: vec![],
        trailing: vec![],
    };
    let text = to_text(&wpl, |_| None);
    assert!(text.starts_with("# GTA IV placement file, version 3\n# inst:"), "{text}");
    assert!(text.ends_with("inst\n0.0, 1.0, -2.5, 0.0, 0.0, 0.0, 1.0, 0x00001A2B, 3, -1, 4, 5\nend\n"), "{text}");
}
