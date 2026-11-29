//! More cases of the name hashes, the type extensions and the dictionary.

use super::*;

#[test]
fn bytes_are_folded_to_lower_case_and_forward_slashes() {
    assert_eq!(normalize_byte(b'A'), b'a');
    assert_eq!(normalize_byte(b'Z'), b'z');
    assert_eq!(normalize_byte(b'a'), b'a');
    assert_eq!(normalize_byte(b'\\'), b'/');
    assert_eq!(normalize_byte(b'/'), b'/');
    assert_eq!(normalize_byte(0xC4), 0xC4);
    assert_eq!(normalize_byte(b'0'), b'0');
}

#[test]
fn the_short_hash_is_joaat_for_plain_lower_case_names() {
    assert_eq!(hash32(b"adder"), 0xB779_A091);
    assert_eq!(hash32(b"ADDER"), 0xB779_A091);
    assert_eq!(hash32(b"a\\b"), hash32(b"a/b"));
    assert_eq!(hash32(b""), 0);
}

#[test]
fn a_quote_ends_the_short_hash_even_without_a_closing_one() {
    assert_eq!(hash32(b"\"foo"), hash32(b"foo"));
    assert_eq!(hash32(b"\"\"foo"), hash32(b""));
    assert_eq!(hash32(b"fo\"o"), hash32(b"fo\"o"), "a quote inside a name is just a byte");
    assert_ne!(hash32(b"fo\"o"), hash32(b"fo"));
}

#[test]
fn the_long_hashes_of_nothing_are_zero_and_differ_by_folding() {
    assert_eq!(hash64(b""), 0);
    assert_eq!(hash64_raw(b""), 0);
    assert_eq!(hash64(b"ABC"), hash64(b"abc"));
    assert_ne!(hash64_raw(b"ABC"), hash64_raw(b"abc"));
    assert_eq!(hash64(b"a\\b"), hash64(b"a/b"));
    assert_ne!(hash64_raw(b"a\\b"), hash64_raw(b"a/b"));
    assert_ne!(hash64(b"abc"), hash64(b"abd"));
}

#[test]
fn the_names_of_the_types_are_given_with_their_family_prefix() {
    assert_eq!(extension_for_type(0).as_deref(), Some("rpf"));
    assert_eq!(extension_for_type(2).as_deref(), Some("#dr"));
    assert_eq!(extension_for_type(64).as_deref(), Some("mrf"));
    assert_eq!(extension_for_type(65).as_deref(), Some("cut"));
    assert_eq!(extension_for_type(67).as_deref(), Some("#cd"));
    assert_eq!(extension_for_type(18).as_deref(), Some("#vert"));
    assert_eq!(extension_for_type(19), None);
    assert_eq!(extension_for_type(116), None);
}

#[test]
fn the_extension_of_an_unknown_type_is_made_from_its_number() {
    assert_eq!(type_extension(2), "#dr");
    assert_eq!(type_extension(40), "type40");
    assert_eq!(type_extension(200), "type200");
    assert_eq!(type_extension(u8::MAX), "bin");
}

#[test]
fn the_registered_extensions_with_a_dot_have_no_family_prefix() {
    assert_eq!(extension_type("mrf"), Some(64));
    assert_eq!(extension_type("cut"), Some(65));
    assert_eq!(extension_type("zmrf"), None);
    assert_eq!(extension_type("rdb"), Some(64 + 33));
    assert_eq!(extension_type("iasf"), Some(64 + 28));
    assert_eq!(extension_type(""), None);
    assert_eq!(extension_type("#"), None);
    assert_eq!(extension_type("zrpf"), None, "rpf is the one type that has no prefix");
}

#[test]
fn a_path_gets_its_folder_in_lower_case_and_the_extension_of_its_type() {
    assert_eq!(with_type("Levels/Props/Barrel", 2), "levels/props/Barrel.#dr");
    assert_eq!(with_type("Barrel", 255), "Barrel");
    assert_eq!(with_type("A/B", 255), "a/B");
    assert_eq!(with_type("x", 40), "x.type40");
}

#[test]
fn the_dictionary_counts_its_hashes_and_ignores_long_or_unusable_texts() {
    let mut d = Dictionary::default();
    assert!(d.is_empty());
    assert_eq!(d.len(), 0);
    d.add(&"a/".repeat(600));
    assert!(d.is_empty(), "texts over 1024 bytes are left out");
    d.add("%s");
    d.add("a");
    assert!(d.is_empty(), "a single character is no name, a format string is not a path");
    d.add("data/file.xml");
    assert!(!d.is_empty());
    assert_eq!(d.len(), 4, "data/file.xml, data/file, file.xml and file");
}

#[test]
fn a_hash_that_is_known_already_does_not_replace_the_first_text() {
    let mut d = Dictionary::default();
    d.add("one/Same.xml");
    d.add("two/Same.xml");
    let hash = hash64(b"same");
    assert_eq!(d.find(hash, None, 255).as_deref(), Some("Same"));
    assert_eq!(d.find(hash64(b"two/same"), None, 255).as_deref(), Some("two/Same"));
}

#[test]
fn a_name_needs_both_hashes_when_both_are_given() {
    let mut d = Dictionary::default();
    d.add("props/barrel");
    let hash = hash64(b"props/barrel");
    assert!(d.find(hash, Some(hash32(b"props/barrel")), 2).is_some());
    assert!(d.find(hash, Some(hash32(b"props/barrel") ^ 1), 2).is_none());
    assert!(d.find(hash, None, 2).is_some());
    assert!(d.find(hash ^ 1, None, 2).is_none());
}

#[test]
fn files_named_next_to_a_name_are_its_variants_and_the_variants_of_its_beginnings() {
    let mut tried = Vec::new();
    related("car_body_lod", &mut |n| tried.push(n.to_owned()));
    assert_eq!(tried.len(), 30);
    assert_eq!(tried[0], "car_body_lod");
    assert!(tried.contains(&"car_body_lod_hi".to_owned()));
    assert!(tried.contains(&"car_body+hi".to_owned()));
    assert!(tried.contains(&"car_metadata".to_owned()));
    let mut single = Vec::new();
    related("plain", &mut |n| single.push(n.to_owned()));
    assert_eq!(single.len(), 10);
}

#[test]
fn numbered_names_exist_only_for_the_grid_types() {
    let count = |type_id, part| {
        let mut n = 0;
        numbered(type_id, part, &mut |_| n += 1);
        n
    };
    assert_eq!(count(79, 0), 512);
    assert_eq!(count(100, 511), 512);
    assert_eq!(count(115, 7), 512);
    assert_eq!(count(104, 99), 100);
    assert_eq!(count(104, 100), 0);
    assert_eq!(count(105, 0), 100);
    assert_eq!(count(6, 79), 80 * 300);
    assert_eq!(count(6, 80), 0);
    assert_eq!(count(2, 0), 0);
    assert_eq!(GRID_PARTS, 512);
}

#[test]
fn tokens_are_runs_of_name_characters_with_a_letter() {
    assert_eq!(tokens(b"ab data\\x.xml 123 a_b-c ###"), ["a_b-c", "data/x.xml"]);
    assert_eq!(tokens(b""), Vec::<String>::new());
    assert_eq!(tokens(b"same same other"), ["other", "same"]);
    let long = "x".repeat(256);
    assert!(tokens(long.as_bytes()).is_empty());
    let longest = "x".repeat(255);
    assert_eq!(tokens(longest.as_bytes()), [longest]);
}

#[test]
fn path_hashes_leave_out_a_recognised_extension_only() {
    let plain = path_hashes("props/barrel");
    assert_eq!(plain.file_type, None);
    assert_eq!(plain.hash64, hash64(b"props/barrel"));
    let typed = path_hashes("props/barrel.rpf");
    assert_eq!((typed.file_type, typed.hash32), (Some(0), hash32(b"props/barrel")));
    let unknown = path_hashes("props/barrel.zzz");
    assert_eq!((unknown.file_type, unknown.hash64), (None, hash64(b"props/barrel.zzz")));
    assert_eq!(path_hashes("a.b/c").file_type, None);
}

#[test]
fn candidate_paths_need_a_slash_or_a_known_extension_and_a_clean_form() {
    assert_eq!(candidate_path("data/file").as_deref(), Some("data/file"));
    assert_eq!(candidate_path("movie.BK2").as_deref(), Some("movie.BK2"));
    assert_eq!(candidate_path("sound.awc").as_deref(), Some("sound.awc"));
    assert_eq!(candidate_path("common:/data\\x.zdr").as_deref(), Some("data/x.zdr"));
    for bad in
        ["ab", "plainword", "x:/data/f.zdr", "common:/", "a/./b", "a/b/", "a<b/c", "a|b/c", "a b/\u{7f}c", "99:/ab/c d"]
    {
        let allowed_space = bad == "99:/ab/c d";
        assert_eq!(candidate_path(bad).is_some(), allowed_space, "{bad:?}");
    }
    assert_eq!(candidate_path(&"a/".repeat(600)), None);
}
