use super::super::*;

#[test]
fn hungarian_prefixes_are_dropped_only_before_a_capital_and_a_lowercase_letter() {
    assert_eq!(humanize("iCount"), "Count");
    assert_eq!(humanize("vOffset"), "Offset");
    assert_eq!(humanize("aBc"), "Bc");
    assert_eq!(humanize("abc"), "Abc");
    assert_eq!(humanize("fXY"), "F XY");
    assert_eq!(humanize("fA"), "F a", "a one-letter word is no acronym");
}

#[test]
fn acronyms_stay_in_capitals() {
    assert_eq!(humanize("XMLParser"), "XML parser");
    assert_eq!(humanize("ID"), "ID");
    assert_eq!(humanize("id"), "Id");
    assert_eq!(humanize("A"), "A");
    assert_eq!(humanize("lodDistLOD2"), "Lod dist LOD2");
}

#[test]
fn underscores_and_spaces_separate_words() {
    assert_eq!(humanize("two words here"), "Two words here");
    assert_eq!(humanize("_leading"), "Leading");
    assert_eq!(humanize("trailing_"), "Trailing");
    assert_eq!(humanize("a__b"), "A b");
}

#[test]
fn digits_stay_with_their_word_and_a_capital_after_one_starts_a_new_word() {
    assert_eq!(humanize("Value2"), "Value2");
    assert_eq!(humanize("Value2Max"), "Value2 max");
    assert_eq!(humanize("aB"), "A b");
}

#[test]
fn empty_names_and_hashes_are_left_alone() {
    assert_eq!(humanize(""), "");
    assert_eq!(humanize("hash_"), "hash_");
    assert_eq!(humanize("hash_ABCDEF01"), "hash_ABCDEF01");
}

#[test]
fn a_name_that_only_starts_like_a_hash_is_not_one() {
    assert_eq!(humanize("hashValue"), "Hash value");
}
