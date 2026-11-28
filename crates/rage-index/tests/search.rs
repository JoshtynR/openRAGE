//! Searching an index built from a synthetic game folder.

mod common;

use common::{Scratch, gxt2, rpf7, update, vpaths};
use rage_core::hash::joaat;
use rage_index::{HitReason, Index, LANGUAGES, language_of, parse_hash};

fn game_index(s: &Scratch) -> Index {
    s.write(
        "common.rpf",
        &rpf7(&[
            ("models/adder.bin", &[1]),
            ("models/adder_hi.bin", &[1]),
            ("models/the_adder_wreck.bin", &[1]),
            ("models/sadder.bin", &[1]),
            ("data/weapons.meta", b"<Item>WEAPON_PISTOL</Item><Item>weapon_knife</Item>"),
            ("data/a_b.txt", b"under score"),
            ("data/axb.txt", b"no score"),
            ("data/100%.txt", b"percent"),
        ]),
    );
    s.write(
        "lang.rpf",
        &rpf7(&[
            ("lang/american/global.gxt2", &gxt2(&[(0x1111_1111, "Hello driver"), (0x2222_2222, "Garage door")])),
            ("lang/german/global.gxt2", &gxt2(&[(0x1111_1111, "Hallo Fahrer"), (0x2222_2222, "Garagentor Garage")])),
            ("misc/readme.txt", b"driver notes"),
        ]),
    );
    let mut index = s.open();
    update(&mut index, &s.game());
    index
}

#[test]
fn an_empty_query_has_no_hits_and_a_zero_hash() {
    let s = Scratch::new();
    let index = game_index(&s);
    for q in ["", "   "] {
        let r = index.search(q, 10, None).unwrap();
        assert!(r.hits.is_empty() && !r.limited && r.dictionary.is_empty());
        assert_eq!((r.query_hash, r.hash), (0, None));
    }
}

#[test]
fn the_result_carries_the_hash_of_the_query_text() {
    let s = Scratch::new();
    let index = game_index(&s);
    let r = index.search("  Adder  ", 10, None).unwrap();
    assert_eq!(r.query_hash, joaat("Adder"));
    assert_eq!(r.query_hash, 0xB779_A091);
    assert_eq!(r.hash, None);
}

#[test]
fn name_hits_come_exact_first_then_prefix_then_the_rest_by_length() {
    let s = Scratch::new();
    let index = game_index(&s);
    assert_eq!(
        vpaths(&index, "adder"),
        [
            "common.rpf/models/adder.bin",
            "common.rpf/models/adder_hi.bin",
            "common.rpf/models/sadder.bin",
            "common.rpf/models/the_adder_wreck.bin"
        ]
    );
}

#[test]
fn names_match_without_regard_to_case() {
    let s = Scratch::new();
    let index = game_index(&s);
    assert_eq!(vpaths(&index, "ADDER_HI"), ["common.rpf/models/adder_hi.bin"]);
}

#[test]
fn every_name_hit_says_why_it_matched() {
    let s = Scratch::new();
    let index = game_index(&s);
    let r = index.search("sadder", 10, None).unwrap();
    assert_eq!(r.hits.len(), 1);
    assert_eq!(r.hits[0].reason, HitReason::Name);
    assert_eq!(r.hits[0].name, "sadder.bin");
    assert_eq!(r.hits[0].size, 1);
}

#[test]
fn a_query_with_a_slash_also_searches_the_path() {
    let s = Scratch::new();
    let index = game_index(&s);
    assert_eq!(vpaths(&index, "models/adder.b"), ["common.rpf/models/adder.bin"]);
    assert_eq!(vpaths(&index, "models\\adder.b"), ["common.rpf/models/adder.bin"]);
    assert!(vpaths(&index, "models").is_empty() || vpaths(&index, "models").iter().all(|v| v.contains("models")));
}

#[test]
fn wildcards_in_the_query_are_taken_literally() {
    let s = Scratch::new();
    let index = game_index(&s);
    assert_eq!(vpaths(&index, "a_b"), ["common.rpf/data/a_b.txt"]);
    assert_eq!(vpaths(&index, "100%"), ["common.rpf/data/100%.txt"]);
    assert!(vpaths(&index, "%").iter().all(|v| v.contains('%')));
}

#[test]
fn the_limit_cuts_the_hits_and_says_so() {
    let s = Scratch::new();
    let index = game_index(&s);
    let r = index.search("adder", 2, None).unwrap();
    assert_eq!(r.hits.len(), 2);
    assert!(r.limited);
    let r = index.search("adder", 4, None).unwrap();
    assert_eq!(r.hits.len(), 4);
    assert!(!r.limited);
}

#[test]
fn a_query_is_a_hash_in_hex_with_or_without_the_prefix_and_in_decimal() {
    for (text, expected) in [
        ("0xB779A091", Some(0xB779_A091)),
        ("0Xb779a091", Some(0xB779_A091)),
        ("b779a091", Some(0xB779_A091)),
        ("3078201489", Some(0xB779_A091)),
        ("-1216765807", Some(0xB779_A091)),
        ("  0x10 ", Some(16)),
        ("0x", None),
        ("0xZZ", None),
        ("0x100000000", None),
        ("deadbeef", None),
        ("12345", Some(12345)),
        ("1234", None),
        ("4294967296", None),
        ("-2147483649", None),
        ("-2147483648", Some(0x8000_0000)),
        ("12a45", None),
        ("", None),
    ] {
        assert_eq!(parse_hash(text), expected, "{text:?}");
    }
}

#[test]
fn a_hash_finds_the_entries_whose_name_or_stem_has_it() {
    let s = Scratch::new();
    s.write("x.rpf", &rpf7(&[("models/adder.bin", &[1]), ("models/adder.ytd", &[2]), ("other.bin", &[3])]));
    let mut index = s.open();
    update(&mut index, &s.game());
    let r = index.search("0xB779A091", 10, None).unwrap();
    assert_eq!(r.hash, Some(0xB779_A091));
    let mut found: Vec<&str> = r.hits.iter().map(|h| h.vpath.as_str()).collect();
    found.sort();
    assert_eq!(found, ["x.rpf/models/adder.bin", "x.rpf/models/adder.ytd"]);
    assert!(r.hits.iter().all(|h| h.reason == HitReason::NameHash));
    assert_eq!(index.search("3078201489", 10, None).unwrap().hits.len(), 2);
}

#[test]
fn a_hash_finds_the_strings_of_the_dictionary() {
    let s = Scratch::new();
    let index = game_index(&s);
    let r = index.search(&format!("0x{:08X}", joaat("WEAPON_PISTOL")), 10, None).unwrap();
    assert_eq!(r.dictionary, ["WEAPON_PISTOL"]);
    assert_eq!(index.search("0x12345678", 10, None).unwrap().dictionary, Vec::<String>::new());
}

#[test]
fn a_hash_finds_string_table_labels() {
    let s = Scratch::new();
    let index = game_index(&s);
    let r = index.search("0x22222222", 10, None).unwrap();
    let found: Vec<&str> = r.hits.iter().map(|h| h.vpath.as_str()).collect();
    assert_eq!(found, ["lang.rpf/lang/american/global.gxt2", "lang.rpf/lang/german/global.gxt2"]);
    assert!(r.hits.iter().all(|h| h.reason == HitReason::Content));
}

#[test]
fn the_language_filter_drops_texts_of_other_languages() {
    let s = Scratch::new();
    let index = game_index(&s);
    let hits = |q: &str, lang: Option<&str>| -> Vec<String> {
        index.search(q, 50, lang).unwrap().hits.into_iter().map(|h| h.vpath).collect()
    };
    assert_eq!(hits("garage", None).len(), 2);
    assert_eq!(hits("garage", Some("german")), ["lang.rpf/lang/german/global.gxt2"]);
    assert_eq!(hits("garage", Some("AMERICAN")), ["lang.rpf/lang/american/global.gxt2"]);
    assert!(hits("garage", Some("french")).is_empty());
    assert_eq!(hits("0x22222222", Some("german")), ["lang.rpf/lang/german/global.gxt2"]);
}

#[test]
fn texts_outside_a_language_folder_pass_every_language_filter() {
    let s = Scratch::new();
    let index = game_index(&s);
    let r = index.search("notes", 50, Some("french")).unwrap();
    assert_eq!(r.hits.iter().map(|h| h.vpath.as_str()).collect::<Vec<_>>(), ["lang.rpf/misc/readme.txt"]);
    assert_eq!(r.hits[0].reason, HitReason::Content);
}

#[test]
fn text_search_needs_every_term_and_matches_word_starts() {
    let s = Scratch::new();
    let index = game_index(&s);
    assert_eq!(vpaths(&index, "weapon_p weapon_k"), ["common.rpf/data/weapons.meta"]);
    assert!(vpaths(&index, "weapon missing").is_empty());
    assert_eq!(vpaths(&index, "WEAPON_KNIFE"), ["common.rpf/data/weapons.meta"]);
}

#[test]
fn a_name_hit_is_not_repeated_as_a_text_hit() {
    let s = Scratch::new();
    s.write("x.rpf", &rpf7(&[("pistol.txt", b"pistol pistol pistol")]));
    let mut index = s.open();
    update(&mut index, &s.game());
    let r = index.search("pistol", 10, None).unwrap();
    assert_eq!(r.hits.len(), 1);
    assert_eq!(r.hits[0].reason, HitReason::Name);
}

#[test]
fn languages_are_read_from_the_path() {
    assert_eq!(LANGUAGES.len(), 15);
    assert!(LANGUAGES.windows(2).all(|w| w[0] < w[1]), "sorted and distinct");
    for (path, expected) in [
        ("x/lang/american/a.gxt2", Some("american")),
        ("x/GERMANDLC.RPF/a", Some("german")),
        ("x/spanish_rel.rpf/a", Some("spanish")),
        ("x/mexican_final.rpf/a", Some("mexican")),
        ("common/text/german.gxt", Some("german")),
        ("x/portuguese.rpf/a", Some("portuguese")),
        ("x/brazilian/a", Some("brazilian")),
        ("x/germandlcx.rpf/a", None),
        ("x/english/a", None),
        ("", None),
    ] {
        assert_eq!(language_of(path), expected, "{path:?}");
    }
}
