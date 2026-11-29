use super::support::{be, lines, one, read, root_only};
use super::*;

#[test]
fn map_problems_are_reported() {
    let owner = |key: fn(u32, u32) -> u32, header: &[u8]| {
        one(false, |d, buf| {
            let (k, i) = (d.info(UINT, 0, 0), d.info(SINT, 0, 0));
            let at = d.add("tf", MAP, 1, 24, key(k, i));
            put(buf, at, header);
        })
    };
    let mut h = vec![1, 0, 0, 0, 0, 0, 0, 0];
    h.extend(pointer(9, 0, false));
    h.extend(1u16.to_be_bytes());
    assert_eq!(root_only(&owner(|k, i| k << 16 | i, &h)), ["tf: map block 9 not found"]);
    let mut h = vec![1, 0, 0, 0, 0, 0, 0, 0];
    h.extend(pointer(1, 0, false));
    h.extend(1u16.to_be_bytes());
    assert_eq!(root_only(&owner(|_, i| 0xFFF << 16 | i, &h)), ["tf: map Key entry missing"]);
    assert_eq!(root_only(&owner(|k, _| k << 16 | 0xFFF, &h)), ["tf: map Item entry missing"]);

    let mut far = vec![1, 0, 0, 0, 0, 0, 0, 0];
    far.extend(pointer(1, 0x10000, false));
    far.extend(2u16.to_be_bytes());
    let (xml, errors) = read(&owner(|k, i| k << 16 | i, &far));
    assert_eq!(errors, ["map offset out of range (count 2)"]);
    assert_eq!(
        xml,
        lines(&["<tsone>", " <tf>", "  <error>map offset out of range (count 2)</error>", " </tf>", "</tsone>"])
    );

    let mut to_nowhere = vec![1, 0, 0, 0, 0, 0, 0, 0];
    to_nowhere.extend(pointer(2, 0, false));
    to_nowhere.extend(1u16.to_be_bytes());
    let mut pair = vec![0u8; 16];
    put(&mut pair, 8, &pointer(9, 0, false));
    let mut spec = one(false, |d, buf| {
        let (k, i) = (d.info(UINT, 0, 0), d.info(STRUCTURE, 3, nm("tsone")));
        let at = d.add("tf", MAP, 1, 24, k << 16 | i);
        put(buf, at, &to_nowhere);
    });
    spec.blocks.push((ARRAYINFO, pair));
    let (xml, errors) = read(&spec);
    assert_eq!(errors, ["tf: map item block not found"]);
    // The map's element is closed before the error is written.
    assert_eq!(xml, lines(&["<tsone>", " <tf>", " </tf>", " <error>tf: map item block not found</error>", "</tsone>"]));
}

#[test]
fn a_map_header_without_the_leading_one_has_its_count_and_pointer_elsewhere() {
    let mut header = vec![0u8; 24];
    header[2..4].copy_from_slice(&1u16.to_be_bytes());
    header[16..24].copy_from_slice(&pointer(2, 0, false));
    let mut pair = vec![0u8; 16];
    put(&mut pair, 0, &be(0x1234));
    put(&mut pair, 8, &(77i32).to_be_bytes());
    let mut spec = one(false, |d, buf| {
        let (k, i) = (d.info(UINT, 0, 0), d.info(SINT, 0, 0));
        let at = d.add("tf", MAP, 1, 24, k << 16 | i);
        put(buf, at, &header);
    });
    spec.blocks.push((ARRAYINFO, pair));
    let (xml, errors) = read(&spec);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        xml,
        lines(&[
            "<tsone>",
            " <tf>",
            "  <Item key=\"hash_00001234\">",
            "   <Value value=\"77\" />",
            "  </Item>",
            " </tf>",
            "</tsone>",
        ])
    );
}

#[test]
fn damaged_files_are_errors() {
    let message = |file: &[u8]| parse(file).unwrap_err().to_string();
    assert_eq!(message(b""), "invalid PSO file: no PSIN section");
    assert!(!is_pso(b"") && is_pso(b"PSIN") && !is_pso(b"PMAP"));
    assert_eq!(message(&[b"PSIN".as_slice(), &be(4)].concat()), "invalid PSO file: section PSIN has bad length 4");
    assert_eq!(
        message(&[b"PSIN".as_slice(), &be(0x100)].concat()),
        "invalid PSO file: section PSIN has bad length 256"
    );
    let section = |ident: &[u8; 4]| [ident.as_slice(), &be(8)].concat();
    assert_eq!(message(&section(b"PSIN")), "invalid PSO file: no PMAP section");
    assert_eq!(message(&[section(b"PSIN"), section(b"PMAP")].concat()), "invalid PSO file: no PSCH section");

    let spec = one(false, |d, _| {
        d.add("tf", UINT, 0, 4, 0);
    });
    let file = spec.build();
    let mut with_tail = file.clone();
    with_tail.extend([0; 4]);
    assert!(parse(&with_tail).is_ok());

    let at = |ident: &[u8; 4]| file.windows(4).position(|w| w == ident).unwrap();
    let psch = at(b"PSCH");
    let element = psch + u32::from_be_bytes(file[psch + 16..psch + 20].try_into().unwrap()) as usize;
    let mut unknown = file.clone();
    unknown[element] = 2;
    assert_eq!(message(&unknown), "invalid PSO file: unknown schema element type 2");
    let mut many_entries = file.clone();
    many_entries[element + 2..element + 4].copy_from_slice(&500u16.to_be_bytes());
    assert!(message(&many_entries).starts_with("invalid PSO file: read of 4 bytes at 0x"));
    let mut many_blocks = file.clone();
    let pmap = at(b"PMAP");
    many_blocks[pmap + 12..pmap + 14].copy_from_slice(&500u16.to_be_bytes());
    assert!(message(&many_blocks).starts_with("invalid PSO file: read of 4 bytes at 0x"));
}

#[test]
fn an_rdr2_pointer_that_misses_its_block_falls_back_to_the_older_layout() {
    // The offset 5 is stored the GTA V way; the bytes after the word, which RDR2 would read as
    // the high bits of the offset, point far beyond the block.
    let mut raw = pointer(1, 5, false);
    raw[4] = 1;
    let mut spec = one(true, |d, buf| {
        let at = d.add("tf", STRING, 1, 8, 0);
        put(buf, at, &raw);
    });
    spec.blocks.insert(0, (1, b"xxxxxhello\0".to_vec()));
    spec.root = 2;
    let (xml, errors) = read(&spec);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(xml, lines(&["<tsone>", " <tf>hello</tf>", "</tsone>"]));
}
