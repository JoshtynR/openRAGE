use super::*;

fn hashed_tag(name: &str) -> String {
    format!("hash_{:08X}", joaat(name))
}

#[test]
fn a_hash_is_a_hex_tag_or_the_hash_of_a_name() {
    assert_eq!(hash_of("hash_0933ABCD"), 0x0933_ABCD);
    assert_eq!(hash_of("hash_0933abcd"), 0x0933_ABCD);
    assert_eq!(hash_of(""), 0);
    assert_eq!(hash_of("lamp"), joaat("lamp"));
    assert_eq!(hash_of("hash_xyz"), joaat("hash_xyz"), "not hex: a name like any other");
    assert_eq!(hash_of("hash_123456789"), joaat("hash_123456789"), "too long for 32 bits");
    assert_eq!(hash_of("hash_"), joaat("hash_"));
}

#[test]
fn tags_match_by_name_or_by_hash() {
    let xml = format!("<r><Name/><{}/><Other/></r>", hashed_tag("Id"));
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let root = doc.root_element();
    assert!(child(root, "Name").is_some());
    assert!(child(root, "id").is_some(), "the hash of a name ignores case");
    assert!(child(root, "Missing").is_none());
    assert_eq!(items(root).count(), 0);
}

#[test]
fn the_values_of_an_element_are_read_leniently() {
    let doc = roxmltree::Document::parse(
        r#"<r><a> hash_0000000A </a><b/><c value="12"/><d value="x"/><e value="-1.5"/></r>"#,
    )
    .unwrap();
    let get = |n: &str| doc.root_element().children().find(|c| c.has_tag_name(n));
    assert_eq!(text_hash(get("a")), 10);
    assert_eq!(text_hash(get("b")), 0);
    assert_eq!(text_hash(None), 0);
    assert_eq!(attr_value::<u8>(get("c")), Some(12));
    assert_eq!(attr_value::<u8>(get("d")), None);
    assert_eq!(attr_value::<f32>(get("e")), Some(-1.5));
    assert_eq!(attr_value::<u8>(get("b")), None);
    assert_eq!(attr_value::<u8>(None), None);
}

#[test]
fn a_file_that_is_not_xml_or_has_a_document_type_is_refused() {
    assert!(parse_ped_list("<a>").is_err());
    assert!(parse_outfits("").is_err());
    assert!(parse_ped_list("<!DOCTYPE a [<!ENTITY x \"y\">]><a/>").is_err());
}

#[test]
fn a_ped_list_needs_its_init_data() {
    let error = parse_ped_list("<CPedModelInfo__InitDataList/>").unwrap_err();
    assert_eq!(error.to_string(), "no ped list (InitDatas) in this file");
}

#[test]
fn peds_without_a_name_are_skipped_and_a_missing_base_is_empty() {
    let xml = r#"<L><InitDatas>
        <Item><Name> A_C_Cow </Name></Item>
        <Item><hash_93124EBD>META_Base_Male</hash_93124EBD></Item>
        <Item><Name></Name><hash_93124EBD>X</hash_93124EBD></Item>
        <NotAnItem><Name>Ghost</Name></NotAnItem>
        <Item><Name>CS_X</Name><hash_93124EBD>
            META_Base_Female
        </hash_93124EBD></Item>
        </InitDatas></L>"#;
    let peds = parse_ped_list(xml).unwrap();
    assert_eq!(
        peds,
        [
            Ped { name: "A_C_Cow".into(), base: String::new() },
            Ped { name: "CS_X".into(), base: "META_Base_Female".into() }
        ]
    );
    assert_eq!(base_fragment(&peds[0]), ".yft");
}

#[test]
fn the_names_in_a_ped_list_may_be_hashes() {
    let xml = format!(
        "<L><{init}><Item><{name}>CS_Hashed</{name}></Item></{init}></L>",
        init = hashed_tag("InitDatas"),
        name = hashed_tag("Name")
    );
    assert_eq!(parse_ped_list(&xml).unwrap()[0].name, "CS_Hashed");
}

#[test]
fn a_file_without_outfits_is_an_error() {
    assert_eq!(parse_outfits("<root/>").unwrap_err().to_string(), "no outfits in this file");
}

#[test]
fn an_outfit_without_parts_or_expressions_is_empty() {
    let outfits =
        parse_outfits("<r><outfits><Item/><Item><other><Item><x/></Item></other></Item></outfits></r>").unwrap();
    assert_eq!(outfits, [Outfit::default(), Outfit::default()]);
}

#[test]
fn missing_values_of_a_part_are_zero_and_bad_expressions_are_dropped() {
    let xml = r#"<r><outfits><Item>
        <parts><Item><drawable>lamp</drawable><tint1 value="7"/><tint2 value="999"/></Item></parts>
        <expressions><Item><id value="5"/><value value="0.5"/></Item><Item><id value="x"/><value value="1"/></Item>
          <Item><id value="6"/></Item></expressions>
        </Item></outfits></r>"#;
    let outfit = &parse_outfits(xml).unwrap()[0];
    assert_eq!(
        outfit.assets,
        [Asset { drawable: joaat("lamp"), tints: [0, 7, 0], ..Asset::default() }],
        "a tint that does not fit a byte is zero"
    );
    assert_eq!(outfit.expressions, [(5, 0.5)]);
}

#[test]
fn an_index_needs_its_header_and_skips_what_it_cannot_place() {
    assert!(AssetIndex::from_text("").is_none());
    assert!(AssetIndex::from_text("openrage-rdr2-metapeds 2\n").is_none());
    let text = "openrage-rdr2-metapeds 1\nL\tp.rpf\t0000000a/0000000b\nO\t00000001\t0\nO\t00000002\t5\nO\tzz\t0\n\
                M\t00000003\t0\t4\nM\t00000003\t0\t70000\nM\t00000004\t9\t1\nM\t00000005\t0\tx\nL\tonly-two\n";
    let index = AssetIndex::from_text(text).unwrap();
    assert_eq!(index.counts(), (1, 1));
    let place = Location { archive: "p.rpf".into(), chain: vec![10, 11] };
    assert_eq!(index.outfit_file("anything"), None);
    assert_eq!(index.drawable(3), Some(&DrawableAt { file: place, index: 4 }));
    assert!(index.drawable(4).is_none() && index.drawable(5).is_none());
}

#[test]
fn every_copy_of_a_model_is_kept_in_order() {
    let a = Location { archive: "a.rpf".into(), chain: vec![1] };
    let b = Location { archive: "b.rpf".into(), chain: vec![2] };
    let mut index = AssetIndex::default();
    index.drawables.insert(9, vec![DrawableAt { file: b.clone(), index: 2 }, DrawableAt { file: a.clone(), index: 0 }]);
    let back = AssetIndex::from_text(&index.to_text()).unwrap();
    let copies: Vec<&str> = back.drawable_copies(9).iter().map(|d| d.file.archive.as_str()).collect();
    assert_eq!(copies, ["b.rpf", "a.rpf"]);
    assert_eq!(back.drawable(9).map(|d| d.index), Some(2), "the first copy is the one the game uses");
    assert!(back.drawable_copies(10).is_empty());
}

#[test]
fn the_text_form_lists_each_place_once_before_its_uses() {
    let place = Location { archive: "p.rpf".into(), chain: vec![0xff] };
    let mut index = AssetIndex::default();
    index.outfits.insert(2, vec![place.clone()]);
    index.outfits.insert(1, vec![place.clone()]);
    index.drawables.insert(7, vec![DrawableAt { file: place, index: 3 }]);
    assert_eq!(
        index.to_text(),
        "openrage-rdr2-metapeds 1\nL\tp.rpf\t000000ff\nO\t00000001\t0\nO\t00000002\t0\nM\t00000007\t0\t3\n"
    );
}

#[test]
fn albedo_flags_are_read_per_guid_once() {
    let xml = "<a>\n<hash_B03B6E39 value=\"true\" />\n<guid>one</guid>\n<hash_B03B6E39 value=\"true\" />\n\
               <hash_B03B6E39 value=\"false\" />\n<guid>hash_0000002A</guid>\n<hash_B03B6E39 value=\"false\"/>\n\
               <guid>no-flag</guid>\n</a>";
    let t = TintedAlbedos::from_xml(xml);
    assert_eq!(t.len(), 2);
    assert!(t.is_tinted(joaat("one"), None), "a flag before any guid is ignored, the second flag of a guid too");
    assert!(!t.is_tinted(42, None));
    assert!(!t.is_tinted(joaat("no-flag"), None));
    assert!(TintedAlbedos::from_xml("").is_empty());
}

#[test]
fn a_texture_without_an_entry_is_tinted_when_its_variant_is_ninety_something() {
    let t = TintedAlbedos::default();
    assert!(t.is_tinted(0, Some("HAIR_c0_990_AB")));
    assert!(t.is_tinted(0, Some("hair_c0_999")));
    assert!(!t.is_tinted(0, Some("hair_c0_098_ab")));
    assert!(!t.is_tinted(0, Some("hair_c0_99_ab")), "three digits");
    assert!(!t.is_tinted(0, Some("hair_c0_99x_ab")));
    assert!(t.is_tinted(0, Some("999")), "a bare number is its own variant");
    assert!(!t.is_tinted(0, None));
}
