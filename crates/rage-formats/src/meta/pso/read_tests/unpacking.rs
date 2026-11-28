use super::*;

#[test]
fn pointers_and_numbers_are_unpacked() {
    assert_eq!(ptr_at(&[0, 0, 0, 1], 0), Ok(1));
    assert_eq!(ptr_at(&[0, 0, 0, 1, 0x02], 0), Ok(1));
    assert_eq!(ptr_at(&[0, 0, 0, 1, 0x02, 0x01], 0), Ok(1 | 0x0102 << 32));
    assert_eq!(ptr_at(&[0, 0], 0), Err("read of 4 bytes at 0x0 beyond data of 0x2".to_owned()));
    assert_eq!(unpack_with(0x0012_3002, 12), (2, 0x123));
    assert_eq!(unpack_with(0x0030_5002, 20), (2, 3));
    assert_eq!(u64_at(&[0, 0, 0, 0, 0, 0, 1, 0], 0), Ok(256));
    assert_eq!(f32_at(&1.5f32.to_be_bytes(), 0), Ok(1.5));
    assert_eq!(u16_at(&[1], 0), Err("read of 2 bytes at 0x0 beyond data of 0x1".to_owned()));
    assert_eq!(byte_at(&[1], 3), Err("offset 0x3 beyond data".to_owned()));
}

#[test]
fn flag_words_follow_the_subtype() {
    let d = [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08];
    let entry = |sub, key| Entry { sub, key, ..Entry::default() };
    assert_eq!(flag_words(&d, 0, &entry(0, 0)), Ok(vec![0x0102_0304]));
    assert_eq!(flag_words(&d, 0, &entry(1, 0)), Ok(vec![0x0102]));
    assert_eq!(flag_words(&d, 0, &entry(2, 0)), Ok(vec![1]));
    assert_eq!(flag_words(&d, 0, &entry(4, 64 << 16)), Ok(vec![0x0102_0304, 0x0506_0708]));
    assert_eq!(flag_words(&d, 0, &entry(4, 0)), Ok(vec![0x0102_0304]));
    assert_eq!(flag_words(&d, 0, &entry(3, 0)), Err("unexpected flags subtype 3".to_owned()));
    assert_eq!(flag_words(&d, 6, &entry(0, 0)), Err("read of 4 bytes at 0x6 beyond data of 0x8".to_owned()));
    assert!(bit_set(&[0b100, 1], 2) && bit_set(&[0, 1], 32) && !bit_set(&[0b100], 1));
    assert!(!bit_set(&[1], -1) && !bit_set(&[1], 32));
}

#[test]
fn small_helpers_describe_vectors_and_arrays() {
    assert_eq!(vector_len(FLOAT2), Some(2));
    assert_eq!(vector_len(FLOAT3A), Some(3));
    assert_eq!(vector_len(FLOAT4), Some(4));
    assert_eq!(vector_len(FLOAT), None);
    assert_eq!(vector_array_dims(FLOAT2), Some((8, 2)));
    assert_eq!(vector_array_dims(FLOAT3), Some((16, 3)));
    assert_eq!(vector_array_dims(VEC4V), Some((16, 4)));
    assert_eq!(vector_array_dims(UINT), None);
    assert_eq!(vector_attrs("v", &[1.0, 2.0]), "v x=\"1\" y=\"2\"");
    assert_eq!(be_floats(&[0x3F, 0x80, 0, 0, 0x40, 0, 0, 0], 2), "1, 2");
    assert_eq!(be_u32s(vec![&[0, 0, 1, 0], &[0, 0, 0, 2]]), [256, 2]);
    let texts = [
        // A long field is shown unsigned, a long array signed.
        (LONG, vec![0xFF; 8], "-1"),
        (SBYTE, vec![0x80], "-128"),
        (BOOL, vec![1], "1"),
        (USHORT, vec![0xFF, 0xFE], "65534"),
        (SINT, vec![0xFF, 0xFF, 0xFF, 0xFF], "4294967295"),
        (FLOAT, 0.25f32.to_be_bytes().to_vec(), "0.25"),
    ];
    for (kind, bytes, text) in texts {
        let (size, format) = scalar_format(kind).unwrap();
        assert_eq!((size, format(&bytes)), (bytes.len(), text.to_owned()), "kind {kind:#x}");
    }
    assert!(scalar_format(FLOAT3).is_none());
}

#[test]
fn array_item_entries_are_found_by_the_low_bits_of_the_key() {
    let info = StructInfo {
        length: 0,
        entries: vec![Entry { kind: UINT, ..Entry::default() }, Entry { kind: USHORT, ..Entry::default() }],
    };
    let entry = |key| Entry { key, ..Entry::default() };
    assert_eq!(array_item_entry(&entry(1), &info).map(|e| e.kind), Some(USHORT));
    assert_eq!(array_item_entry(&entry(5 << 16 | 1), &info).map(|e| e.kind), Some(USHORT));
    assert_eq!(array_item_entry(&entry(0x1_0000), &info).map(|e| e.kind), Some(UINT));
    assert!(array_item_entry(&entry(7), &info).is_none());
    let (plain, string) = (Entry { sub: 1, ..Entry::default() }, Entry { kind: STRING, ..Entry::default() });
    assert!(!is_external_array(&plain, &Entry::default()));
    assert!(is_external_array(&Entry { sub: 5, ..plain }, &Entry::default()));
    assert!(is_external_array(&plain, &string));
    assert!(is_external_array(&Entry { sub: 4, ..plain }, &Entry { sub: 3, ..Entry::default() }));
}
