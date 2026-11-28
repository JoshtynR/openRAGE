use super::super::*;

#[test]
fn a_declaration_is_split_into_its_parts() {
    use SpanKind::*;
    assert_eq!(
        highlight(r#"<?xml version="1.0" encoding="UTF-8"?>"#),
        [
            (Punctuation, "<?"),
            (Tag, "xml"),
            (Punctuation, " "),
            (Attribute, "version"),
            (Punctuation, "="),
            (Value, "\"1.0\""),
            (Punctuation, " "),
            (Attribute, "encoding"),
            (Punctuation, "="),
            (Value, "\"UTF-8\""),
            (Punctuation, "?>"),
        ]
    );
}

#[test]
fn an_element_with_text_and_a_closing_tag() {
    use SpanKind::*;
    assert_eq!(
        highlight("  <name>ufo core</name>"),
        [
            (Text, "  "),
            (Punctuation, "<"),
            (Tag, "name"),
            (Punctuation, ">"),
            (Text, "ufo core"),
            (Punctuation, "</"),
            (Tag, "name"),
            (Punctuation, ">"),
        ]
    );
}

#[test]
fn a_self_closing_tag_ends_with_slash_and_bracket() {
    use SpanKind::*;
    assert_eq!(highlight("<br/>"), [(Punctuation, "<"), (Tag, "br"), (Punctuation, "/>")]);
    assert_eq!(
        highlight(r#"<a b="c"/>"#),
        [
            (Punctuation, "<"),
            (Tag, "a"),
            (Punctuation, " "),
            (Attribute, "b"),
            (Punctuation, "="),
            (Value, "\"c\""),
            (Punctuation, "/>")
        ]
    );
}

#[test]
fn a_value_with_spaces_and_a_slash_stays_one_span() {
    let spans = highlight(r#"<a b="x y/z" />"#);
    assert!(spans.contains(&(SpanKind::Value, "\"x y/z\"")), "{spans:?}");
}

#[test]
fn lines_without_tags_are_text_and_empty_lines_have_no_spans() {
    assert_eq!(highlight("just words"), [(SpanKind::Text, "just words")]);
    assert!(highlight("").is_empty());
    assert_eq!(highlight("ünï <b>çödé</b>")[0], (SpanKind::Text, "ünï "));
}

#[test]
fn unfinished_tags_run_to_the_end_of_the_line() {
    use SpanKind::*;
    assert_eq!(highlight("<a"), [(Punctuation, "<"), (Tag, "a")]);
    assert_eq!(
        highlight(r#"<a b="x"#),
        [(Punctuation, "<"), (Tag, "a"), (Punctuation, " "), (Attribute, "b"), (Punctuation, "="), (Value, "\"x")]
    );
}

#[test]
fn the_spans_always_add_up_to_the_line() {
    for line in [
        r#"<?xml version="1.0"?>"#,
        "<!-- note -->",
        r#"  <Item type="CEntityDef" key='x'>"#,
        "</Item> trailing",
        "<a><b>c</b></a>",
        "< >",
        "<<>>",
    ] {
        let joined: String = highlight(line).iter().map(|s| s.1).collect();
        assert_eq!(joined, line);
    }
}
