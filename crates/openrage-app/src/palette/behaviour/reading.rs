use super::super::*;

fn item(model: &str, slots: &[(&str, &str)]) -> String {
    let slot = |(paint, worn): &(&str, &str)| {
        format!("<Item><hash_A2039C71 value=\"{paint}\"/><hash_41F13680 value=\"{worn}\"/></Item>")
    };
    let slots: String = slots.iter().map(slot).collect();
    format!(
        "<Item><modelName>{model}</modelName><hash_99C68B00><Item><hash_E0E9752E>{slots}</hash_E0E9752E></Item></hash_99C68B00></Item>"
    )
}

fn document(items: &[String]) -> String {
    format!("<Root><variationData>{}</variationData></Root>", items.concat())
}

#[test]
fn xml_that_cannot_be_read_gives_no_variations() {
    assert!(parse_carvariations("not xml at all").is_empty());
    assert!(parse_carvariations("").is_empty());
    assert!(parse_carvariations("<Root><a></Root>").is_empty());
    assert!(parse_carvariations("<!DOCTYPE a [<!ENTITY x \"y\">]><Root>&x;</Root>").is_empty());
}

#[test]
fn a_model_gets_its_slots_in_order_under_a_lowercase_trimmed_name() {
    let xml = document(&[item("  CART07 ", &[("1", "2"), ("3", "4")])]);
    let found = parse_carvariations(&xml);
    assert_eq!(found.len(), 1);
    assert_eq!(found["cart07"], [VehicleSlot { paint: 1, worn: 2 }, VehicleSlot { paint: 3, worn: 4 }]);
}

#[test]
fn only_the_first_variation_counts() {
    let xml = "<Root><Item><modelName>a</modelName><hash_99C68B00>\
        <Item><hash_E0E9752E><Item><hash_A2039C71 value=\"1\"/><hash_41F13680 value=\"1\"/></Item></hash_E0E9752E></Item>\
        <Item><hash_E0E9752E><Item><hash_A2039C71 value=\"9\"/><hash_41F13680 value=\"9\"/></Item></hash_E0E9752E></Item>\
        </hash_99C68B00></Item></Root>";
    assert_eq!(parse_carvariations(xml)["a"], [VehicleSlot { paint: 1, worn: 1 }]);
}

#[test]
fn the_first_entry_of_a_model_wins() {
    let xml = document(&[item("a", &[("1", "1")]), item("A", &[("2", "2")])]);
    assert_eq!(parse_carvariations(&xml)["a"], [VehicleSlot { paint: 1, worn: 1 }]);
}

#[test]
fn missing_or_bad_numbers_are_zero_and_big_ones_stop_at_255() {
    let xml = document(&[item("a", &[("x", "300"), ("-1", "")])]);
    assert_eq!(
        parse_carvariations(&xml)["a"],
        [VehicleSlot { paint: 0, worn: 255 }, VehicleSlot { paint: 0, worn: 0 }]
    );
    let bare = "<Root><Item><modelName>b</modelName><hash_99C68B00><Item><hash_E0E9752E><Item/></hash_E0E9752E></Item></hash_99C68B00></Item></Root>";
    assert_eq!(parse_carvariations(bare)["b"], [VehicleSlot { paint: 0, worn: 0 }]);
}

#[test]
fn entries_without_a_name_or_without_slots_are_skipped() {
    let no_name = "<Root><Item><hash_99C68B00><Item><hash_E0E9752E/></Item></hash_99C68B00></Item></Root>";
    assert!(parse_carvariations(no_name).is_empty());
    let no_variation = "<Root><Item><modelName>a</modelName></Item></Root>";
    assert!(parse_carvariations(no_variation).is_empty());
    let no_slots = "<Root><Item><modelName>a</modelName><hash_99C68B00><Item/></hash_99C68B00></Item></Root>";
    assert!(parse_carvariations(no_slots).is_empty());
}

#[test]
fn a_model_with_an_empty_slot_list_has_no_slots() {
    let xml = document(&[item("a", &[])]);
    assert_eq!(parse_carvariations(&xml)["a"], []);
}
