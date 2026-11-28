use super::super::*;

fn field<'a>(n: &'a Node, name: &str) -> Option<&'a str> {
    n.fields.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

fn item_label(inner: &str) -> String {
    let xml = format!("<Root><Item>{inner}<n><m>1</m></n></Item></Root>");
    parse(&xml).unwrap().children[0].label.clone()
}

#[test]
fn xml_that_is_not_well_formed_is_an_error() {
    assert!(parse("<a><b></a>").is_err());
    assert!(parse("").is_err());
    assert!(parse("just text").is_err());
}

#[test]
fn a_document_type_declaration_is_refused() {
    assert!(parse("<!DOCTYPE a [<!ENTITY x \"y\">]><a>&x;</a>").is_err());
}

#[test]
fn the_ranges_point_into_the_text() {
    let xml = "<?xml version=\"1.0\"?>\n<Root>\n <list><Item>a</Item><Item><v>1</v></Item></list>\n</Root>";
    let root = parse(xml).unwrap();
    assert_eq!(&xml[root.range.clone()], &xml[xml.find("<Root>").unwrap()..]);
    let item = &root.children[0].children[0];
    assert_eq!(&xml[item.range.clone()], "<Item><v>1</v></Item>");
}

#[test]
fn simple_children_become_named_fields_and_the_root_keeps_its_type_name() {
    let root = parse("<rage__Thing><fValue value=\"2\"/><iCount value=\"3\"/><size>big</size></rage__Thing>").unwrap();
    assert_eq!(root.label, "rage::Thing");
    assert_eq!(root.tag, "rage__Thing");
    assert_eq!(
        root.fields,
        [("Value".into(), "2".into()), ("Count".into(), "3".into()), ("Size".into(), "big".into())]
    );
    assert!(root.children.is_empty());
}

#[test]
fn attributes_other_than_value_ones_are_fields_in_front() {
    let root = parse(r#"<Root version="2" lang="en" type="T" key="K"><v value="1"/></Root>"#).unwrap();
    assert_eq!(root.fields[..2], [("Lang".into(), "en".into()), ("Version".into(), "2".into())]);
    assert_eq!(root.fields[2], ("V".into(), "1".into()));
    assert_eq!(root.fields.len(), 3);
}

#[test]
fn a_type_attribute_names_the_type_with_double_underscores_as_colons() {
    let root = parse(r#"<Root><camera type="rage__cutfCameraObject"><sub><x>1</x></sub></camera></Root>"#).unwrap();
    assert_eq!(root.children[0].label, "Camera (rage::cutfCameraObject)");
}

#[test]
fn items_are_numbered_and_named_after_their_type() {
    let xml = r#"<Root><list><Item type="rage__A"><n><m>1</m></n></Item><Item><n><m>1</m></n></Item></list></Root>"#;
    let list = &parse(xml).unwrap().children[0];
    assert_eq!(list.label, "List (2)");
    assert_eq!(list.children[0].label, "rage::A #1");
    assert_eq!(list.children[1].label, "#2");
}

#[test]
fn a_key_attribute_names_the_item_before_any_field_does() {
    let xml = r#"<Root><Item key="slot"><name>other</name><n><m>1</m></n></Item></Root>"#;
    assert_eq!(parse(xml).unwrap().children[0].label, "#1 · slot");
}

#[test]
fn the_name_fields_are_tried_in_order() {
    assert_eq!(item_label("<id>7</id><name>first</name>"), "#1 · first");
    assert_eq!(item_label("<Id>7</Id><modelName>m</modelName>"), "#1 · m");
    assert_eq!(item_label("<id>7</id>"), "#1 · 7");
}

#[test]
fn a_field_ending_in_name_names_the_item_when_no_known_field_does() {
    assert_eq!(item_label("<weaponName>PISTOL</weaponName>"), "#1 · PISTOL");
    assert_eq!(item_label("<some_name>x</some_name>"), "#1 · x");
    assert_eq!(item_label("<Name2>x</Name2>"), "#1");
    assert_eq!(item_label("<aName>x</aName>"), "#1 · x");
}

#[test]
fn empty_names_are_not_used() {
    assert_eq!(item_label("<name></name><cName value=\"\"/>"), "#1");
}

#[test]
fn a_list_of_simple_items_keeps_them_as_numbered_fields() {
    let xml = "<Root><list><Item>a</Item><Item>b</Item><Item>c</Item></list></Root>";
    let root = parse(xml).unwrap();
    assert!(root.fields.is_empty());
    let list = &root.children[0];
    assert_eq!(list.label, "List (3)");
    assert_eq!(list.fields, [("#1".into(), "a".into()), ("#2".into(), "b".into()), ("#3".into(), "c".into())]);
}

#[test]
fn the_count_in_the_label_needs_a_list_of_nothing_but_items() {
    let xml = "<Root><mixed><Item><a><b>1</b></a></Item><other>1</other></mixed></Root>";
    assert_eq!(parse(xml).unwrap().children[0].label, "Mixed");
    let single = "<Root><one><Item><a><b>1</b></a></Item></one></Root>";
    assert_eq!(parse(single).unwrap().children[0].label, "One (1)");
}

#[test]
fn counting_covers_every_level() {
    let xml = "<Root><a><b><c>1</c></b></a><d><e><f>1</f></e></d></Root>";
    let root = parse(xml).unwrap();
    assert_eq!(root.count(), 5, "the root, a, b, d and e; c and f are fields");
    assert_eq!(root.children[0].count(), 2);
}

#[test]
fn flag_values_over_nine_also_show_in_hex() {
    let shown = |name: &str, v: &str| {
        let xml = format!("<Root><{name} value=\"{v}\"/></Root>");
        parse(&xml).unwrap().fields[0].1.clone()
    };
    assert_eq!(shown("flags", "255"), "255  (0xFF)");
    assert_eq!(shown("iBlockFlags", "4294967295"), "4294967295  (0xFFFFFFFF)");
    assert_eq!(shown("flags", "9"), "9");
    assert_eq!(shown("flags", "-1"), "-1");
    assert_eq!(shown("flags", "0x10"), "0x10");
    assert_eq!(shown("count", "255"), "255");
}

#[test]
fn vectors_join_the_axes_that_are_there() {
    let root = parse(r#"<Root><q x="1" y="2" z="3" w="4"/><p x="1" z="3"/></Root>"#).unwrap();
    assert_eq!(field(&root, "Q"), Some("1, 2, 3, 4"));
    assert_eq!(field(&root, "P"), Some("1, 3"));
}

#[test]
fn text_values_are_trimmed_and_an_empty_one_is_a_dash() {
    let root = parse("<Root><a>  padded  </a><b></b><c>   </c><d>two  spaces</d></Root>").unwrap();
    assert_eq!(field(&root, "A"), Some("padded"));
    assert_eq!(field(&root, "B"), Some("—"));
    assert_eq!(field(&root, "C"), Some("—"));
    assert_eq!(field(&root, "D"), Some("two  spaces"));
}

#[test]
fn arrays_on_several_lines_become_one_short_line() {
    let numbers: Vec<String> = (1..=20).map(|n| n.to_string()).collect();
    let few = "<Root><a>\n 1 2\n 3\n</a></Root>";
    assert_eq!(field(&parse(few).unwrap(), "A"), Some("1 2 3"));
    let many = format!("<Root><a>\n{}\n</a></Root>", numbers.join("\n"));
    let shown = field(&parse(&many).unwrap(), "A").unwrap().to_owned();
    assert_eq!(shown, "1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 … (20 values)");
    let exactly = format!("<Root><a>\n{}\n</a></Root>", numbers[..16].join("\n"));
    assert!(!field(&parse(&exactly).unwrap(), "A").unwrap().contains('…'));
}

#[test]
fn a_single_word_on_its_own_line_is_not_an_array() {
    assert_eq!(field(&parse("<Root><a>\n word\n</a></Root>").unwrap(), "A"), Some("word"));
}
